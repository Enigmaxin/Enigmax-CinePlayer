// SPDX-License-Identifier: GPL-3.0-or-later
// Explicitly selected for clear SACD images. No scan during generic probing.
#include "libavutil/intreadwrite.h"
#include "avformat.h"
#include "demux.h"
#include "internal.h"

typedef struct {
    int stride, skip, dst, channels, pos, index, packets, started, used;
    uint32_t first, last, next;
    int64_t pts, frames;
    uint8_t sector[2048], frame[65536];
} Sacd;

static int sector_at(AVFormatContext *s, uint32_t lsn)
{
    Sacd *a = s->priv_data;
    int64_t off = (int64_t)lsn * a->stride + a->skip;
    if (avio_tell(s->pb) != off && avio_seek(s->pb, off, SEEK_SET) != off)
        return AVERROR(EIO);
    return avio_read(s->pb, a->sector, 2048) == 2048 ? 0 : AVERROR_INVALIDDATA;
}

static int frames_at(const uint8_t *p)
{
    return p[1] >= 60 || p[2] >= 75 ? -1 : (p[0] * 60 + p[1]) * 75 + p[2];
}

static int sacd_header(AVFormatContext *s)
{
    Sacd *a = s->priv_data;
    uint8_t *b = a->sector;
    int64_t size = avio_size(s->pb);
    uint32_t toc, alternate;
    int count, blocks;
    AVStream *st;
    a->stride = 2048;
    if (sector_at(s,510) < 0 || memcmp(b,"SACDMTOC",8)) {
        a->stride = 2064;
        a->skip = 12;
        if (sector_at(s,510) < 0 || memcmp(b,"SACDMTOC",8))
            return AVERROR_INVALIDDATA;
    }
    toc = AV_RB32(b+64);
    alternate = AV_RB32(b+72);
    if (!toc) toc = alternate;
    if (!toc || toc > UINT32_MAX-256 || sector_at(s,toc) < 0 ||
        (memcmp(b,"TWOCHTOC",8) && memcmp(b,"MULCHTOC",8)))
        return AVERROR_INVALIDDATA;
    a->dst = !(b[21] & 15);
    a->channels = b[32];
    a->first = a->next = AV_RB32(b+72);
    a->last = AV_RB32(b+76);
    a->frames = frames_at(b+64);
    count = b[69];
    blocks = AV_RB16(b+10);
    if (a->channels < 2 || a->channels > 6 || b[20] != 4 ||
        (!a->dst && (b[21]&15) != 2 && (b[21]&15) != 3) ||
        !count || !blocks || blocks > 256 || a->frames <= 0 ||
        a->first <= toc || a->last < a->first || a->last == UINT32_MAX ||
        ((int64_t)a->last+1)*a->stride > size)
        return AVERROR_INVALIDDATA;
    st = avformat_new_stream(s,NULL);
    if (!st) return AVERROR(ENOMEM);
    st->codecpar->codec_type = AVMEDIA_TYPE_AUDIO;
    st->codecpar->codec_id = a->dst ? AV_CODEC_ID_DST : AV_CODEC_ID_DSD_MSBF;
    st->codecpar->sample_rate = 352800;
    av_channel_layout_default(&st->codecpar->ch_layout,a->channels);
    avpriv_set_pts_info(st,64,1,75);
    st->duration = a->frames;
    st->start_time = 0;
    for (int i=1; i<blocks; ++i) {
        if (sector_at(s,toc+i) < 0) return AVERROR_INVALIDDATA;
        if (!memcmp(b,"SACDTRL2",8)) {
            int base = frames_at(b+8);
            for (int j=0; j<count; ++j) {
                int start = frames_at(b+8+4*j)-base;
                int end = j+1<count ? frames_at(b+12+4*j)-base : a->frames;
                if (base<0 || start<0 || end<=start || end>a->frames) break;
                if (!avpriv_new_chapter(s,j,st->time_base,start,end,NULL))
                    return AVERROR(ENOMEM);
            }
            break;
        }
    }
    // Reject a corrupt first audio sector before advertising a playable track.
    if (sector_at(s,a->first) < 0) return AVERROR_INVALIDDATA;
    int n = b[0] >> 5, end = 1+2*n+((b[0]>>2)&7)*(3+(b[0]&1));
    for (int i=0; i<n; ++i) end += AV_RB16(b+1+2*i)&2047;
    if (end>2048) return AVERROR_INVALIDDATA;
    return 0;
}

static int sacd_packet(AVFormatContext *s, AVPacket *pkt)
{
    Sacd *a = s->priv_data;
    uint8_t *b = a->sector;
    int ret, sectors = 0;
    for (;;) {
        if (a->index == a->packets) {
            if (a->next > a->last) break;
            if (++sectors>128) return AVERROR_INVALIDDATA;
            if ((ret=sector_at(s,a->next++)) < 0) return ret;
            a->index = 0;
            a->packets = b[0] >> 5;
            a->pos = 1+2*a->packets+((b[0]>>2)&7)*(3+(b[0]&1));
            if (!a->packets) continue;
        }
        unsigned h = AV_RB16(b+1+2*a->index);
        int n = h&2047;
        if (a->pos+n > 2048) return AVERROR_INVALIDDATA;
        if (((h>>11)&7)==2) {
            if ((b[0]&1)!=a->dst) return AVERROR_INVALIDDATA;
            if (h&0x8000) {
                if (a->started) break;
                a->started = 1;
            }
            if (a->started) {
                if (a->used+n > sizeof(a->frame)) return AVERROR_INVALIDDATA;
                memcpy(a->frame+a->used,b+a->pos,n);
                a->used += n;
            }
        }
        a->pos += n;
        a->index++;
    }
    if (!a->started) return AVERROR_EOF;
    if (!a->used || (!a->dst && a->used != 4704*a->channels))
        return AVERROR_INVALIDDATA;
    if ((ret=av_new_packet(pkt,a->used)) < 0) return ret;
    memcpy(pkt->data,a->frame,a->used);
    pkt->pts = pkt->dts = a->pts++;
    pkt->duration = 1;
    pkt->flags |= AV_PKT_FLAG_KEY;
    a->started = a->used = 0;
    return 0;
}

static int sacd_seek(AVFormatContext *s, int stream, int64_t ts, int flags)
{
    Sacd *a = s->priv_data;
    uint32_t lo = a->first, hi = a->last, best = lo;
    int origin = -1, pts = 0;
    if (flags & (AVSEEK_FLAG_BYTE|AVSEEK_FLAG_FRAME)) return AVERROR(ENOSYS);
    ts = av_clip64(ts,0,a->frames-1);
    // Locate the nearest preceding frame by sector timecode, also for VBR DST.
    for (int step=0; ts && lo<=hi && step<34; ++step) {
        uint32_t mid = step ? lo+(hi-lo)/2 : lo;
        uint32_t at = mid;
        int time = -1;
        for (int i=0; i<40 && at<=hi; ++i,++at) {
            if (sector_at(s,at)<0) return AVERROR(EIO);
            if ((a->sector[0]>>2)&7) {
                time=frames_at(a->sector+1+2*(a->sector[0]>>5));
                break;
            }
        }
        if (time<0) { hi=mid-1; continue; }
        if (origin<0) origin=time;
        time-=origin;
        if (time<0 || time>ts) hi=mid-1;
        else { best=at; pts=time; lo=at+1; }
    }
    a->next = best;
    a->index = a->packets = a->started = a->used = 0;
    a->pts = pts;
    return 0;
}
const FFInputFormat ff_sacd_demuxer = {
    .p.name = "sacd",
    .p.long_name = NULL_IF_CONFIG_SMALL("Super Audio CD image"),
    .p.flags = AVFMT_NO_BYTE_SEEK | AVFMT_NOBINSEARCH | AVFMT_NOGENSEARCH,
    .priv_data_size = sizeof(Sacd),
    .read_header = sacd_header,
    .read_packet = sacd_packet,
    .read_seek = sacd_seek,
};
