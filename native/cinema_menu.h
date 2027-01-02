// SPDX-License-Identifier: GPL-3.0-or-later
// Native popup navigation with an event-driven CinePlayer M appearance.
// Strings remain in HMENU for accessibility; all styling is modal and reversible.
#include <stdlib.h>
#include <wchar.h>
typedef struct CineMenuItem {
    struct CineMenuItem *next;
    HMENU menu;
    UINT position, type;
    ULONG_PTR data;
    wchar_t *label;
    BOOL submenu, back;
} CineMenuItem;
typedef struct {
    CineMenuItem *items;
    HWND host, owner;
    UINT_PTR watch;
    HMENU root;
    HFONT normal, small, back_font;
    HHOOK input_hook;
    HMENU active;
    HBRUSH background;
    int dpi;
    const wchar_t *back;
} CineMenuTheme;
static __thread CineMenuTheme m_theme;
static int m_px(int n) { return MulDiv(n,m_theme.dpi,96); }
static CineMenuItem *m_item(ULONG_PTR data) {
    for(CineMenuItem *i=m_theme.items;i;i=i->next)if((ULONG_PTR)i==data)return i;
    return NULL;
}
#define CINE_MENU_BACK 0x7fff0103u
// Local to this UI thread: translate a click on the large Back row into native
// Left navigation. TrackPopupMenu remains open and keeps its cascade/focus.
static LRESULT CALLBACK m_input(int code,WPARAM wp,LPARAM lp) {
    if(code==MSGF_MENU) {
        MSG *msg=(MSG*)lp;
        if(msg->message==WM_KEYDOWN && msg->wParam==VK_RETURN &&
           m_theme.active && m_theme.active!=m_theme.root &&
           GetMenuItemID(m_theme.active,0)==CINE_MENU_BACK) {
            UINT state=GetMenuState(m_theme.active,0,MF_BYPOSITION);
            if(state!=(UINT)-1 && (state&MF_HILITE)) {
                msg->wParam=VK_LEFT;
            }
        }
        if((msg->message==WM_LBUTTONDOWN || msg->message==WM_LBUTTONUP) &&
           m_theme.active && m_theme.active!=m_theme.root) {
            int pos=MenuItemFromPoint(m_theme.host,m_theme.active,msg->pt);
            if(pos>=0 && GetMenuItemID(m_theme.active,pos)==CINE_MENU_BACK) {
                if(msg->message==WM_LBUTTONUP)
                    PostMessageW(m_theme.host,WM_KEYDOWN,VK_LEFT,0);
                return 1;
            }
        }
    }
    return CallNextHookEx(m_theme.input_hook,code,wp,lp);
}
static LRESULT CALLBACK m_procedure(HWND window,UINT msg,WPARAM wp,LPARAM lp,
                                   UINT_PTR id,DWORD_PTR data) {
    (void)id;(void)data;
    if(msg==WM_MENUSELECT && lp && HIWORD(wp)!=0xffff)
        m_theme.active=(HMENU)lp;
    if(msg==WM_INITMENUPOPUP)m_theme.active=(HMENU)wp;
    // The owner is mpv's window on another input queue. Do not retain a modal
    // menu after that window closes or after this host loses activation.
    if((msg==WM_ACTIVATE&&LOWORD(wp)==WA_INACTIVE)||msg==WM_CANCELMODE||
       (msg==WM_TIMER&&wp==m_theme.watch&&!IsWindow(m_theme.owner))) {
        EndMenu();
    }
    if(msg==WM_MEASUREITEM) {
        MEASUREITEMSTRUCT *mi=(MEASUREITEMSTRUCT*)lp;
        CineMenuItem *i=mi->CtlType==ODT_MENU?m_item(mi->itemData):NULL;
        if(i) {
            HDC dc=GetDC(window);HGDIOBJ old=SelectObject(dc,i->back?m_theme.back_font:m_theme.normal);
            RECT r={0};DrawTextW(dc,i->label,-1,&r,DT_CALCRECT|DT_NOPREFIX|DT_EXPANDTABS);
            SelectObject(dc,old);ReleaseDC(window,dc);
            mi->itemWidth=(UINT)min(m_px(580),max(m_px(220),r.right+m_px(66)));
            mi->itemHeight=(UINT)m_px(i->back?52:(i->type&MFT_SEPARATOR)?9:(wcschr(i->label,L'\n')?57:38));
            return TRUE;
        }
    } else if(msg==WM_DRAWITEM) {
        DRAWITEMSTRUCT *di=(DRAWITEMSTRUCT*)lp;
        CineMenuItem *i=di->CtlType==ODT_MENU?m_item(di->itemData):NULL;
        if(i) {
            RECT r=di->rcItem;HDC dc=di->hDC;
            BOOL disabled=(di->itemState&(ODS_DISABLED|ODS_GRAYED))!=0;
            BOOL selected=!disabled && (di->itemState&ODS_SELECTED);
            FillRect(dc,&r,m_theme.background);
            if(i->back) {
                RECT back=r;InflateRect(&back,-m_px(5),-m_px(4));
                HGDIOBJ ob=SelectObject(dc,GetStockObject(DC_BRUSH)),op=SelectObject(dc,GetStockObject(NULL_PEN));
                COLORREF saved=SetDCBrushColor(dc,selected?RGB(32,69,104):RGB(22,51,78));
                RoundRect(dc,back.left,back.top,back.right,back.bottom,m_px(10),m_px(10));
                SetDCBrushColor(dc,saved);SelectObject(dc,op);SelectObject(dc,ob);
            }
            if(i->type&MFT_SEPARATOR) {
                RECT rule={r.left+m_px(12),(r.top+r.bottom)/2,r.right-m_px(12),(r.top+r.bottom)/2+1};
                HBRUSH b=CreateSolidBrush(RGB(46,66,85));FillRect(dc,&rule,b);DeleteObject(b);return TRUE;
            }
            if(selected || (di->itemState&ODS_CHECKED)) {
                RECT hover=r;InflateRect(&hover,-m_px(5),-m_px(2));
                HBRUSH b=(HBRUSH)GetStockObject(DC_BRUSH);
                COLORREF saved=SetDCBrushColor(dc,selected?RGB(32,69,104):RGB(19,56,98));
                HGDIOBJ ob=SelectObject(dc,b),op=SelectObject(dc,GetStockObject(NULL_PEN));
                RoundRect(dc,hover.left,hover.top,hover.right,hover.bottom,m_px(8),m_px(8));
                if(di->itemState&ODS_CHECKED) {
                    RECT stripe={hover.left,hover.top+m_px(4),hover.left+m_px(3),hover.bottom-m_px(4)};
                    SetDCBrushColor(dc,RGB(135,213,255));FillRect(dc,&stripe,b);
                }
                SetDCBrushColor(dc,saved);SelectObject(dc,ob);SelectObject(dc,op);
            }
            RECT label={r.left+m_px(32),r.top,r.right-m_px(30),r.bottom};
            const wchar_t *second=wcschr(i->label,L'\n');
            HGDIOBJ old=SelectObject(dc,i->back?m_theme.back_font:m_theme.normal);SetBkMode(dc,TRANSPARENT);
            SetTextColor(dc,disabled?RGB(161,170,174):RGB(237,240,242));
            if(second) {
                label.left=r.left+m_px(16);label.right=r.right-m_px(38);
                label.top+=m_px(6);label.bottom=label.top+m_px(23);
                DrawTextW(dc,i->label,(int)(second-i->label),&label,DT_SINGLELINE|DT_NOPREFIX|DT_END_ELLIPSIS);
                SelectObject(dc,m_theme.small);SetTextColor(dc,disabled?RGB(144,157,166):RGB(177,210,239));
                label.top+=m_px(25);label.bottom=r.bottom;
                DrawTextW(dc,second+1,-1,&label,DT_SINGLELINE|DT_NOPREFIX|DT_END_ELLIPSIS);
            } else DrawTextW(dc,i->label,-1,&label,DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX|DT_EXPANDTABS|DT_END_ELLIPSIS);
            SelectObject(dc,old);
            if(di->itemState&ODS_CHECKED) {
                HPEN pen=CreatePen(PS_SOLID,max(1,m_px(2)),RGB(135,213,255));HGDIOBJ op=SelectObject(dc,pen);
                int x=second && !i->submenu?r.right-m_px(27):r.left+m_px(12),cy=(r.top+r.bottom)/2;
                line(dc,x,cy,x+m_px(4),cy+m_px(4));line(dc,x+m_px(4),cy+m_px(4),x+m_px(12),cy-m_px(5));
                SelectObject(dc,op);DeleteObject(pen);
            }
            if(i->submenu) {
                HPEN pen=CreatePen(PS_SOLID,max(1,m_px(1)),RGB(177,210,239));HGDIOBJ op=SelectObject(dc,pen);
                int x=r.right-m_px(15),cy=(r.top+r.bottom)/2;
                line(dc,x-m_px(4),cy-m_px(4),x,cy);line(dc,x,cy,x-m_px(4),cy+m_px(4));
                SelectObject(dc,op);DeleteObject(pen);
            }
            return TRUE;
        }
    }
    return DefSubclassProc(window,msg,wp,lp);
}
static BOOL m_decorate(HMENU menu,int depth) {
    if(depth>16)return FALSE;
    if(depth>0 && !InsertMenuW(menu,0,MF_BYPOSITION|MF_STRING,CINE_MENU_BACK,m_theme.back))return FALSE;
    MENUINFO info={0};info.cbSize=sizeof(info);info.fMask=MIM_BACKGROUND;info.hbrBack=m_theme.background;
    SetMenuInfo(menu,&info);
    int count=GetMenuItemCount(menu);
    for(int n=0;n<count;n++) {
        MENUITEMINFOW mi={0};mi.cbSize=sizeof(mi);mi.fMask=MIIM_FTYPE|MIIM_DATA|MIIM_SUBMENU|MIIM_STRING;
        if(!GetMenuItemInfoW(menu,(UINT)n,TRUE,&mi))return FALSE;
        CineMenuItem *i=(CineMenuItem*)calloc(1,sizeof(*i));if(!i)return FALSE;
        i->label=(wchar_t*)calloc((size_t)mi.cch+1,sizeof(wchar_t));
        if(!i->label){free(i);return FALSE;}
        i->menu=menu;i->position=(UINT)n;i->type=mi.fType;i->data=mi.dwItemData;i->submenu=mi.hSubMenu!=NULL;
        i->back=depth>0 && n==0 && GetMenuItemID(menu,0)==CINE_MENU_BACK;
        HMENU child=mi.hSubMenu;
        mi.dwTypeData=i->label;mi.cch++;
        if(!GetMenuItemInfoW(menu,(UINT)n,TRUE,&mi)){free(i->label);free(i);return FALSE;}
        // Rust escapes literal ampersands for native menus. DT_NOPREFIX must
        // display the same single character while HMENU keeps its own string.
        wchar_t *read=i->label,*write=i->label;
        while(*read){*write++=*read;if(*read==L'&' && read[1]==L'&')read++;read++;}
        *write=L'\0';
        mi.fMask=MIIM_FTYPE|MIIM_DATA;mi.fType=i->type|MFT_OWNERDRAW;mi.dwItemData=(ULONG_PTR)i;
        if(!SetMenuItemInfoW(menu,(UINT)n,TRUE,&mi)){free(i->label);free(i);return FALSE;}
        i->next=m_theme.items;m_theme.items=i;
        if(child && !m_decorate(child,depth+1))return FALSE;
    }
    return TRUE;
}
static void m_reset_background(HMENU menu) {
    MENUINFO info={0};info.cbSize=sizeof(info);info.fMask=MIM_BACKGROUND;SetMenuInfo(menu,&info);
    for(int n=0;n<GetMenuItemCount(menu);n++) {
        HMENU child=GetSubMenu(menu,n);if(child)m_reset_background(child);
    }
}
static void m_remove_back(HMENU menu) {
    if(GetMenuItemID(menu,0)==CINE_MENU_BACK)DeleteMenu(menu,0,MF_BYPOSITION);
    for(int n=0;n<GetMenuItemCount(menu);n++) {
        HMENU child=GetSubMenu(menu,n);if(child)m_remove_back(child);
    }
}
void cine_menu_end(void) {
    if(m_theme.input_hook)UnhookWindowsHookEx(m_theme.input_hook);
    if(m_theme.watch)KillTimer(m_theme.host,m_theme.watch);
    if(m_theme.host)RemoveWindowSubclass(m_theme.host,m_procedure,1);
    if(m_theme.root)m_reset_background(m_theme.root);
    CineMenuItem *i=m_theme.items;
    while(i) {
        MENUITEMINFOW mi={0};mi.cbSize=sizeof(mi);mi.fMask=MIIM_FTYPE|MIIM_DATA;
        mi.fType=i->type;mi.dwItemData=i->data;SetMenuItemInfoW(i->menu,i->position,TRUE,&mi);
        MENUINFO info={0};info.cbSize=sizeof(info);info.fMask=MIM_BACKGROUND;SetMenuInfo(i->menu,&info);
        CineMenuItem *next=i->next;free(i->label);free(i);i=next;
    }
    if(m_theme.root)m_remove_back(m_theme.root);
    if(m_theme.normal)DeleteObject(m_theme.normal);
    if(m_theme.back_font)DeleteObject(m_theme.back_font);
    if(m_theme.small)DeleteObject(m_theme.small);
    if(m_theme.background)DeleteObject(m_theme.background);
    ZeroMemory(&m_theme,sizeof(m_theme));
}
void cine_menu_begin(HMENU menu,HWND host,HWND owner,const wchar_t *back) {
    if(!SetWindowSubclass(host,m_procedure,1,0))return;
    m_theme.host=host;m_theme.owner=owner;m_theme.back=back;
    // No resident polling: this timer exists only for the native modal menu.
    m_theme.watch=SetTimer(host,(UINT_PTR)&m_theme,100,NULL);
    HIGHCONTRASTW hc={sizeof(hc),0,NULL};
    if(SystemParametersInfoW(SPI_GETHIGHCONTRAST,sizeof(hc),&hc,0) && (hc.dwFlags&HCF_HIGHCONTRASTON))return;
    m_theme.dpi=(int)GetDpiForWindow(owner);if(m_theme.dpi<96)m_theme.dpi=96;
    m_theme.root=menu;m_theme.active=menu;
    m_theme.normal=font(m_px(15),400);m_theme.small=font(m_px(12),400);
    m_theme.back_font=font(m_px(18),600);
    m_theme.background=CreateSolidBrush(RGB(11,20,33));
    if(!m_theme.normal || !m_theme.small || !m_theme.back_font || !m_theme.background || !m_decorate(menu,0)){cine_menu_end();return;}
    m_theme.input_hook=SetWindowsHookExW(WH_MSGFILTER,m_input,NULL,GetCurrentThreadId());
    m_theme.host=host;
}
