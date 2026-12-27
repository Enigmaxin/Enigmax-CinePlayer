-- Enigmax CinePlayer: input/timing for the bounded native stereo control panel.
-- Rendering and hit testing share one Rust layout; no subtitle track is changed.
local mp = require 'mp'
local utils = require 'mp.utils'
local options={client='main',nohud=false}
require('mp.options').read_options(options,'enigmax')
local target=options.client
-- Low-frequency resume checkpoints, independent of whether the controls are visible.
mp.add_periodic_timer(5,function()
    if mp.get_property_bool('idle-active',true) then return end
    local pos=mp.get_property_number('time-pos')
    local duration=mp.get_property_number('duration')
    if pos and duration then mp.set_property('user-data/enigmax-checkpoint',table.concat({tostring(pos),tostring(duration),mp.get_property('path','')},'|')) end
end)
local large_controls=false
local xr_controls=false
local projection = 'mono'
local cursor_enabled = true
local last_cursor
local function cursor_publish(value)
    if value==last_cursor then return end
    last_cursor=value
    mp.set_property('user-data/enigmax-cursor',value)
end
local function cursor_remove() cursor_publish('') end
local cursor_time, cursor_paint = -10, -10
local cursor_timer,expiry_timer
local cursor_delay=2.5
local native_mode
local fullscreen=mp.get_property_bool('fullscreen',false)
local cursor_idle=mp.get_property_bool('idle-active',true)
local function expire_cursor()
    expiry_timer=nil
    local left=cursor_delay-(mp.get_time()-cursor_time)
    if left>0 then
        expiry_timer=mp.add_timeout(left,expire_cursor)
    else
        cursor_remove()
    end
end
local function cursor_draw(moved)
    local stereo=projection=='sbs' or projection=='ou' or projection=='framepack'
    local custom=cursor_enabled and stereo and not cursor_idle
    local mode=custom and 'always' or (not cursor_idle and fullscreen and '2500' or 'no')
    if mode~=native_mode then
        mp.set_property('cursor-autohide',mode)
        native_mode=mode
    end
    local now=mp.get_time()
    if moved then cursor_time=now end
    local left=cursor_delay-(now-cursor_time)
    if not custom or left<=0 then
        if expiry_timer then expiry_timer:kill();expiry_timer=nil end
        if cursor_timer then cursor_timer:kill();cursor_timer=nil end
        cursor_remove()
        return
    end
    -- Recheck the latest movement at expiry without allocating a timer per move.
    if not expiry_timer then expiry_timer=mp.add_timeout(left,expire_cursor) end
    if moved and now-cursor_paint<0.016 then
        if not cursor_timer then
            cursor_timer=mp.add_timeout(0.016-(now-cursor_paint),function()
                cursor_timer=nil
                cursor_draw(false)
            end)
        end
        return
    end
    if cursor_timer then cursor_timer:kill();cursor_timer=nil end
    cursor_paint=now
    local w,h=mp.get_osd_size()
    local x,y=mp.get_mouse_pos()
    if not w or not h or not x or not y or x<0 or y<0 or x>w or y>h then cursor_remove();return end
    local views
    if projection=='sbs' then views={{0,0,math.floor(w/2),h},{math.floor(w/2),0,w-math.floor(w/2),h}}
    elseif projection=='ou' then views={{0,0,w,math.floor(h/2)},{0,math.floor(h/2),w,h-math.floor(h/2)}}
    else
        local scale=math.min(w/1920,h/2205)
        local ew,eh=math.floor(1920*scale),math.floor(1080*scale)
        local ox,oy=math.floor((w-ew)/2),math.floor((h-2205*scale)/2)
        views={{ox,oy,ew,eh},{ox,oy+math.floor(1125*scale),ew,eh}}
    end
    local u,v
    for _,r in ipairs(views) do
        if x>=r[1] and x<r[1]+r[3] and y>=r[2] and y<r[2]+r[4] then u=(x-r[1])/r[3];v=(y-r[2])/r[4];break end
    end
    if not u then cursor_remove();return end
    local data={}
    local size=large_controls and math.max(24,math.min(48,h/32)) or math.max(16,math.min(36,h/45))
    for _,r in ipairs(views) do
        local sx,sy=math.max(6,math.floor(size*r[3]/w)),math.max(6,math.floor(size*r[4]/h))
        if xr_controls then
            -- Express the cursor in eye space too, including half-width/height formats.
            local fraction=large_controls and 1/32 or 1/45
            sx=math.max(6,math.min(48,math.floor(r[3]*9/16*fraction)))
            sy=math.max(6,math.min(48,math.floor(r[4]*fraction)))
        end
        local px,py=math.floor(r[1]+u*r[3]),math.floor(r[2]+v*r[4])
        data[#data+1]=px;data[#data+1]=py
        data[#data+1]=sx;data[#data+1]=sy
        data[#data+1]=math.min(sx,r[1]+r[3]-px)
        data[#data+1]=math.min(sy,r[2]+r[4]-py)
    end
    -- Coalesce mouse moves while the client is occupied by a native menu.
    cursor_publish(table.concat(data,'|'))
end
mp.register_script_message('stereo-cursor',function(value)cursor_enabled=value=='yes';cursor_draw(false)end)
local health_timer=mp.add_periodic_timer(2,function()
    if not mp.get_property_bool('idle-active',true) then mp.set_property_number('user-data/enigmax-health',mp.get_time()) end
end)
health_timer:kill()
mp.observe_property('fullscreen','bool',function(_,v) fullscreen=v==true;cursor_draw(false) end)
local visible, dragging, pinned = false, false, false
local hide_delay=0.45
local popup_open = false
local modal_target
local volume_until, volume_feedback = 0, 0
local last_volume=mp.get_property_number('volume')
local last_mute=mp.get_property_bool('mute',false)
local last_activity, last_paint, last_move = 0, 0, 0
local outside_since, mouse_suppressed
local previous = ''
local timer
local zoom_drag, grab=false,nil
local single_click
local function cancel_click()
    grab=nil
    if single_click then single_click:kill();single_click=nil end
end
local startup_choice=false
local function choosing() return startup_choice end
local disc_session, disc_active = false, false
local function disc_menu() return disc_session and disc_active end
local function update_disc_bindings()
    -- libmpv's built-in discnav section sits above script sections. Route this
    -- session through our own equivalent bindings so HUD/popups can own focus.
    if not disc_session then return end
    mp.disable_key_bindings('discnav')
    if not popup_open and disc_menu() then mp.enable_key_bindings('enigmax_disc') else mp.disable_key_bindings('enigmax_disc') end
end
local function screen_click()
    cancel_click()
    if popup_open then return end
    if disc_menu() then mp.commandv('discnav','mouse-click');return end
    if choosing() then
        local x,y=mp.get_mouse_pos()
        mp.commandv('script-message-to',target,'startup-click',tostring(math.floor(x or -1)),tostring(math.floor(y or -1)))
        return
    end
    if mp.get_property_bool('idle-active',true) then
        local x,y=mp.get_mouse_pos()
        mp.commandv('script-message-to',target,'idle-click',tostring(math.floor(x or -1)),tostring(math.floor(y or -1)))
        return
    end
    local delay=mp.get_property_number('options/input-doubleclick-time',300)/1000
    single_click=mp.add_timeout(math.max(0.15,math.min(1,delay+0.03)),function()
        single_click=nil
        if not popup_open and not mp.get_property_bool('idle-active',true) then
            mp.commandv('script-message-to',target,'toggle-pause')
        end
    end)
end
local function number(key)
    local n = mp.get_property_number(key, 0) or 0
    if n ~= n or n == math.huge or n == -math.huge then return 0 end
    return math.max(0, n)
end
local function payload()
    local w, h = mp.get_osd_size()
    local x, y = mp.get_mouse_pos()
    if not w or not h or w < 160 or h < 100 then return nil end
    x, y = math.max(-1, math.min(x or -1, w)), math.max(-1, math.min(y or -1, h))
    return table.concat({w,h,x,y,number('time-pos'),number('duration'),math.min(100,number('volume')),
        mp.get_property_bool('pause',false) and 1 or 0,mp.get_property_bool('mute',false) and 1 or 0,mp.get_time()<volume_until and volume_feedback or 0}, '|')
end
-- Keep the mouse capture limited to the visible shelf in each eye.
-- Logical dimensions match Viewport::for_controls and Layout::presentation.
local function panel_areas(w,h)
    if xr_controls then
        local floor=math.floor
        local lw=math.max(640,math.min(w,floor(h*16/9),3840))
        local lh=floor(lw*9/16)
        local size=floor(lw/(large_controls and 30 or 34))
        local span=floor(lw*55/100)
        local left=floor((lw-span)/2)
        local base=floor(lh*64/100)+2*size
        local function shelf(x,y,ew,eh)
            -- Match Viewport.projected_rect, including odd-sized eyes.
            local px=x+floor(left*ew/lw+0.5)
            local py=y+floor((base-4*size)*eh/lh+0.5)
            return {px,py,px+math.max(1,floor(span*ew/lw+0.5)),
                          py+math.max(1,floor(4*size*eh/lh+0.5))}
        end
        if projection=='sbs' then
            local split=floor(w/2)
            return shelf(0,0,split,h),shelf(split,0,w-split,h)
        elseif projection=='ou' then
            local split=floor(h/2)
            return shelf(0,split,w,h-split),shelf(0,0,w,split)
        elseif projection~='framepack' then
            return shelf(0,0,w,h)
        end
        local scale=math.min(w/1920,h/2205)
        local ew,eh=floor(1920*scale),floor(1080*scale)
        local x,y=floor((w-ew)/2),floor((h-2205*scale)/2)
        return shelf(x,y+floor(1125*scale),ew,eh),shelf(x,y,ew,eh)
    end
    local ph = math.min(h, math.max(large_controls and 120 or 88, math.min(large_controls and 216 or 160, math.floor(h*(large_controls and 0.135 or 0.1)+0.5))))
    if projection == 'framepack' then
        local scale=math.min(w/1920,h/2205)
        local width=math.max(1,math.floor(1920*scale+1e-7))
        local x=math.max(0,math.floor((w-width)/2))
        local top=math.floor(math.max(0,(h-2205*scale)/2))
        local bh=math.min(math.max(1,math.floor(ph*width/w+0.5)),math.max(1,math.floor(1080*scale+1e-7)))
        local first=math.floor(top+1080*scale+1e-7)
        local second=math.floor(top+2205*scale+1e-7)
        return {x,second-bh,x+width,second},{x,first-bh,x+width,first}
    elseif projection == 'ou' then
        local bh=math.max(1,math.floor(ph/2))
        return {0,h-bh,w,h},{0,math.floor(h/2)-bh,w,math.floor(h/2)}
    end
    return {0,h-ph,w,h}
end
local function over_controls()
    local w,h=mp.get_osd_size()
    local x,y=mp.get_mouse_pos()
    if not w or not h or w<=0 or h<=0 or not x or not y then return false end
    local a,b=panel_areas(w,h)
    local function inside(r)return r and x>=r[1] and x<r[3] and y>=r[2] and y<r[4] end
    return inside(a) or inside(b)
end
local function areas()
    update_disc_bindings()
    local w, h = mp.get_osd_size()
    if not w or not h then return end
    mp.set_mouse_area(0,0,w,h,'enigmax_show')
    if popup_open then
        mp.disable_key_bindings('enigmax_show')
        if modal_target then
            mp.set_mouse_area(0,0,w,h,'enigmax_popup')
            mp.enable_key_bindings('enigmax_popup')
        end
        mp.disable_key_bindings('enigmax_bottom');mp.disable_key_bindings('enigmax_top');return
    end
    mp.enable_key_bindings('enigmax_show',zoom_drag and 'allow-hide-cursor' or 'allow-vo-dragging+allow-hide-cursor')
    -- Hidden does not mean unclickable: otherwise a fast first press can
    -- become a VO window drag before Lua has enabled the bottom section.
    if grab or choosing() or mp.get_property_bool('idle-active',true) then
        mp.disable_key_bindings('enigmax_bottom');mp.disable_key_bindings('enigmax_top');return
    end
    if dragging then
        mp.set_mouse_area(0,0,w,h,'enigmax_bottom');mp.disable_key_bindings('enigmax_top')
    else
        local bottom,top=panel_areas(w,h)
        mp.set_mouse_area(bottom[1],bottom[2],bottom[3],bottom[4],'enigmax_bottom')
        if top then
            mp.set_mouse_area(top[1],top[2],top[3],top[4],'enigmax_top');mp.enable_key_bindings('enigmax_top','allow-hide-cursor')
        else mp.disable_key_bindings('enigmax_top') end
    end
    mp.enable_key_bindings('enigmax_bottom','allow-hide-cursor')
end
local function paint(force)
    if not visible or popup_open or choosing() then return end
    local now=mp.get_time()
    if not force and now-last_paint<0.09 then return end
    local data=payload()
    if data and (force or data~=previous) then
        mp.commandv('script-message-to',target,'controls-draw',data)
        previous,last_paint=data,now
    end
end
local function hide()
    visible,dragging=false,false;previous=''
    outside_since=nil
    if timer then timer:kill() end
    areas();mp.commandv('script-message-to',target,'controls-hide')
end
local function show()
    if options.nohud then return end
    if popup_open then return end
    if choosing() or mp.get_property_bool('idle-active',true) then return end
    last_activity=mp.get_time()
    mouse_suppressed=false
    if over_controls() then outside_since=nil else outside_since=outside_since or last_activity end
    if not visible then visible=true;previous='';areas();timer:resume();paint(true) end
end
local function cancel_drag()
    if not dragging then return end
    dragging=false
    mp.commandv('script-message-to',target,'controls-input','cancel','-')
    previous=''
    areas()
end
local function input(kind)
    if kind=='cancel' then cancel_drag();return end
    if popup_open then return end
    show()
    if not visible then return end
    local data=payload()
    if not data then
        if kind=='up' then cancel_drag() end
        return
    end
    if kind=='down' then dragging=true;areas() end
    mp.commandv('script-message-to',target,'controls-input',kind,data)
    if kind=='up' then dragging=false;areas() end
    last_activity=mp.get_time();previous=''
end
timer=mp.add_periodic_timer(0.1,function()
    if pinned or dragging or over_controls() then outside_since=nil;paint(false);return end
    outside_since=outside_since or mp.get_time()
    if mp.get_time()-outside_since>=hide_delay then mouse_suppressed=true;hide() else paint(false) end
end)
timer:kill()
mp.observe_property('user-data/enigmax-zoom-drag','native',function(_,v)
    local enabled=v=='yes' or v==true
    if enabled~=zoom_drag then
        zoom_drag=enabled
        grab=nil
        mp.disable_key_bindings('enigmax_show')
        areas()
    end
end)
local function image_down()
    if not zoom_drag or popup_open or disc_menu() or choosing() or over_controls()
       or mp.get_property_bool('idle-active',true) then return end
    local x,y=mp.get_mouse_pos()
    if x and y then grab={x=x,y=y,t=-1};areas() end
end
local function image_move(flush)
    if not grab then return end
    local x,y=mp.get_mouse_pos()
    local w,h=mp.get_osd_size()
    if not x or not y or not w or not h or w<=0 or h<=0 then return end
    local dx,dy=x-grab.x,y-grab.y
    local now=mp.get_time()
    if not grab.active and dx*dx+dy*dy<25 then return end
    if not flush and now-grab.t<0.016 then return end
    if dx==0 and dy==0 then return end
    if single_click then single_click:kill();single_click=nil end
    if projection=='sbs' then w=w/2
    elseif projection=='ou' then h=h/2
    elseif projection=='framepack' then
        local scale=math.min(w/1920,h/2205)
        w,h=1920*scale,1080*scale
    end
    mp.commandv('script-message-to',target,'zoom','drag',tostring(dx/w),tostring(dy/h))
    grab.x,grab.y,grab.t,grab.active=x,y,now,true
end
local function image_up()
    if grab then
        image_move(true)
        local moved=grab.active
        grab=nil
        areas()
        if moved then return end
    elseif zoom_drag and not (disc_menu() or choosing() or mp.get_property_bool('idle-active',true)) then
        return
    end
    screen_click()
end
mp.set_key_bindings({
    {'mbtn_left',image_up,image_down},
    {'mbtn_left_dbl',function() cancel_click();if not disc_menu() then mp.commandv('cycle','fullscreen') end end},
    {'mouse_move',function()
        image_move(false)
        cursor_draw(true)
        if disc_menu() then mp.commandv('discnav','mouse-move') end
        if not mouse_suppressed or over_controls() or dragging then show() end
        if dragging and mp.get_time()-last_move>0.05 then last_move=mp.get_time();input('move') end
    end},
    {'mouse_leave',function() if grab then grab=nil;areas() end;cursor_time=-10;cursor_remove();if popup_open then return end;if dragging then input('cancel') end;if not pinned then hide() end end},
    {'wheel_up',function() input('wheelup') end},
    {'wheel_down',function() input('wheeldown') end},
},'enigmax_show','force')
mp.enable_key_bindings('enigmax_show',zoom_drag and 'allow-hide-cursor' or 'allow-vo-dragging+allow-hide-cursor')
local disc_keys={}
for _,pair in ipairs({{'LEFT','left'},{'RIGHT','right'},{'UP','up'},{'DOWN','down'},{'ENTER','select'},{'ESC','prev'},{'BS','prev'}}) do
    local nav=pair[2]
    disc_keys[#disc_keys+1]={pair[1],function()mp.commandv('discnav',nav)end}
end
mp.set_key_bindings(disc_keys,'enigmax_disc','force')
mp.disable_key_bindings('enigmax_disc')
mp.observe_property('disc-menu-active','bool',function(_,value)
    disc_active=value==true;update_disc_bindings()
    if disc_session and modal_target then
        mp.commandv('script-message-to',modal_target,'popup-input','disc-state')
    end
end)
mp.observe_property('user-data/enigmax-disc-session','native',function(_,value)
    disc_session=value=='yes'
    if not disc_session then mp.disable_key_bindings('enigmax_disc') end
    update_disc_bindings()
end)
local function control_move()
    cursor_draw(true);if not mouse_suppressed or over_controls() or dragging then show() end
    if dragging and mp.get_time()-last_move>0.05 then last_move=mp.get_time();input('move') end
end
for _,name in ipairs({'enigmax_bottom','enigmax_top'}) do
    mp.set_key_bindings({
        {'mbtn_left',function() input('up') end,function() input('down') end},
        {'mbtn_left_dbl','ignore'},
        {'mouse_move',control_move},
        {'wheel_up',function() input('wheelup') end},
        {'wheel_down',function() input('wheeldown') end},
    },name,'force')
end
mp.register_script_message('configure',function(mode)
    if mode~='mono' and mode~='anaglyph' and mode~='sbs' and mode~='ou' and mode~='framepack' then return end
    projection=mode;previous='';areas();paint(true)
    cursor_draw(false)
end)
mp.register_script_message('show',function()
    show();paint(true)
end)
mp.register_script_message('pin',function(value)
    pinned=value=='yes';if pinned then show();paint(true) else hide() end
end)
mp.register_script_message('popup',function(value)
    popup_open=value=='yes'
    dragging=false;previous='';last_activity=mp.get_time();outside_since=nil
    if popup_open then
        cancel_click();timer:kill();areas()
    else
        areas()
        if visible then timer:resume();paint(true) end
    end
end)
local function modal_input(kind)
    if not modal_target then return end
    mp.commandv('script-message-to',modal_target,'popup-input',kind,payload() or '')
end
local modal_move, modal_timer=0,nil
local function send_modal_move()
    modal_move=mp.get_time()
    cursor_draw(false)
    modal_input('move')
end
local function queue_modal_move()
    cursor_time=mp.get_time()
    local delay=0.016-(cursor_time-modal_move)
    if delay<=0 then
        if modal_timer then modal_timer:kill();modal_timer=nil end
        send_modal_move()
    elseif not modal_timer then
        modal_timer=mp.add_timeout(delay,function()
            modal_timer=nil
            send_modal_move()
        end)
    end
end
local popup_keys={
    {'mbtn_left',function()modal_input('up')end,function()modal_input('down')end},
    {'mbtn_left_dbl',function()modal_input('double')end},
    {'mbtn_right',function()modal_input('close')end},
    {'mouse_move',queue_modal_move},
    {'wheel_up',function()modal_input('wheelup')end},
    {'wheel_down',function()modal_input('wheeldown')end},
    {'ESC',function()modal_input('close')end},
    {'Ctrl+3',function()modal_input('close')end},
    {'q',function()modal_input('close')end},
    {'UP',function()modal_input('previous')end},
    {'DOWN',function()modal_input('next')end},
    {'LEFT',function()modal_input('left')end},
    {'BS',function()modal_input('back')end},
    {'Alt+LEFT',function()modal_input('back')end},
    {'RIGHT',function()modal_input('right')end},
    {'ENTER',function()modal_input('enter')end},
 }
for i=0,9 do
    local message='digit'..i
    table.insert(popup_keys,{tostring(i),function() modal_input(message) end})
    table.insert(popup_keys,{'KP'..i,function() modal_input(message) end})
end
mp.set_key_bindings(popup_keys,'enigmax_popup','force')
mp.disable_key_bindings('enigmax_popup')
mp.register_script_message('stereo-popup',function(client)
    modal_target=client~='' and client or nil
    popup_open=modal_target~=nil
    dragging=false;cancel_click();previous='';last_activity=mp.get_time();outside_since=nil
    if modal_target then timer:kill();areas();modal_input('resize')
    else mp.disable_key_bindings('enigmax_popup');areas();if visible then timer:resume();paint(true)end end
end)
mp.observe_property('osd-dimensions','native',function() previous='';areas();if modal_target then modal_input('resize')end;paint(true);if mp.get_property_bool('idle-active',true) then mp.commandv('script-message-to',target,'idle-draw')end end)
mp.observe_property('volume','number',function(_,value)
    if type(value)~='number' then return end
    if last_volume~=nil and value~=last_volume then
        volume_feedback=value>last_volume and 1 or -1
        volume_until=mp.get_time()+1.8
        show();paint(false)
    end
    last_volume=value
end)
mp.observe_property('mute','bool',function(_,value)
    if value~=last_mute then
        volume_feedback=value and 2 or 3
        volume_until=mp.get_time()+1.8
        show();paint(false)
    end
    last_mute=value
end)
for _,key in ipairs({'pause','duration'}) do
    mp.observe_property(key,'native',function() paint(false) end)
end
mp.observe_property('idle-active','bool',function(_,idle)
    cursor_idle=idle
    if idle then
        health_timer:kill();cursor_time=-10;cursor_draw(false);hide()
        mp.commandv('overlay-remove',63)
    else
        health_timer:resume();mp.commandv('overlay-remove',63);areas();cursor_draw(false)
    end
end)
mp.observe_property('osd-dimensions','native',function()if choosing()then mp.commandv('script-message-to',target,'startup-draw')end end)
mp.register_event('start-file',function() volume_until=0;volume_feedback=0;cursor_time=-10;cursor_remove();cancel_click();mouse_suppressed=false;hide();mp.commandv('overlay-remove',63) end)
mp.register_event('file-loaded',function() areas();if pinned then show();paint(true) end end)
mp.set_key_bindings({
    {'SPACE',function()mp.commandv('script-message-to',target,'startup-choice','continue')end},
    {'ENTER',function()mp.commandv('script-message-to',target,'startup-choice','continue')end},
},'enigmax_startup','force')
mp.disable_key_bindings('enigmax_startup')
mp.set_key_bindings({{'ESC',function()mp.commandv('script-message-to',target,'cancel-opening')end}},'enigmax_opening','force')
mp.disable_key_bindings('enigmax_opening')
mp.observe_property('user-data/enigmax-opening','native',function(_,v)
    if v=='yes' then mp.enable_key_bindings('enigmax_opening') else mp.disable_key_bindings('enigmax_opening') end
end)
local ux_keys={}
for _,pair in ipairs({{'Ctrl+r','8501'},{'Ctrl+g','8510'},{'Ctrl+z','8506'},{'Ctrl+b','8512'}}) do
    local id=pair[2]
    ux_keys[#ux_keys+1]={pair[1],function()if not popup_open and not disc_menu() then mp.commandv('script-message-to',target,'ux',id)end end}
end
mp.set_key_bindings(ux_keys,'enigmax_ux','force')
mp.register_script_message('experience',function(body)
    local settings=utils.parse_json(body)
    if not settings then return end
    outside_since=nil
    hide_delay=tonumber(settings.hide) or 0.45
    large_controls=settings.large==true
    xr_controls=settings.xr==true
    pinned=settings.pinned==true
    if type(settings.keys)=='table' and #settings.keys==4 then
        local bindings={}
        for i,id in ipairs({'8501','8510','8506','8512'}) do
            local action=id
            bindings[#bindings+1]={settings.keys[i],function()if not popup_open and not disc_menu() then mp.commandv('script-message-to',target,'ux',action)end end}
        end
        mp.set_key_bindings(bindings,'enigmax_ux','force')
    end
    if settings.shortcuts then mp.enable_key_bindings('enigmax_ux','allow-hide-cursor') else mp.disable_key_bindings('enigmax_ux') end
    previous='';areas()
    if pinned then show();paint(true) elseif visible then timer:resume();paint(true) end
end)
mp.observe_property('eof-reached','bool',function(_,v)if v then mp.commandv('script-message-to',target,'queue-next',mp.get_property('path',''))end end)
mp.observe_property('user-data/enigmax-startup','native',function(_,value)
    startup_choice=value=='yes'
    if startup_choice then hide();mp.enable_key_bindings('enigmax_startup');mp.commandv('script-message-to',target,'startup-draw')
    else
        mp.disable_key_bindings('enigmax_startup')
        if pinned and value=='no' then show() end
    end
    areas()
end)
mp.register_event('shutdown',function() hide() end)
areas()
mp.commandv('script-message-to',target,'controls-ready')

-- Timers only live while explicitly requested.
local sleep_pause
mp.register_script_message('sleep-pause',function(value)
    if sleep_pause then sleep_pause:kill(); sleep_pause=nil end
    local sec=tonumber(value)
    if sec and sec>0 and sec<=7200 then
        sleep_pause=mp.add_timeout(sec,function() mp.set_property_bool('pause',true);sleep_pause=nil end)
    end
end)
local last_sub
mp.register_event('start-file',function() last_sub=nil end)
mp.set_key_bindings({{'Ctrl+v',function()
    if popup_open or disc_menu() then return end
    local id=mp.get_property_number('sid')
    if id and id>0 then last_sub=id;mp.set_property('sid','no');return end
    local first
    for _,track in ipairs(mp.get_property_native('track-list',{})) do
        if track.type=='sub' then
            first=first or track.id
            if track.id==last_sub then first=last_sub;break end
        end
    end
    if first then mp.set_property_number('sid',first) end
end}},'enigmax_sub_toggle','force')
mp.enable_key_bindings('enigmax_sub_toggle','allow-hide-cursor')

-- Opt in per external SRT. A changed file must be stable for two samples.
local watcher
local function stop_watch()
    if watcher then watcher:kill();watcher=nil;mp.set_property('user-data/enigmax-watch-srt','no') end
end
mp.register_event('end-file',stop_watch)
mp.register_script_message('watch-srt',function()
    if watcher then stop_watch();return end
    local path=mp.get_property('current-tracks/sub/external-filename','')
    local id=mp.get_property_number('sid')
    if not id or not path:lower():match('%.srt$') or path:find('://',1,true) then return end
    local function stamp()
        local st=utils.file_info(path)
        if st and st.is_file and st.size>0 then return tostring(st.mtime)..'/'..tostring(st.size) end
    end
    local previous,candidate=stamp(),nil
    watcher=mp.add_periodic_timer(1,function()
        if path~=mp.get_property('current-tracks/sub/external-filename','') or id~=mp.get_property_number('sid') then stop_watch();return end
        local current=stamp()
        if current and current~=previous and current==candidate then
            previous=current;mp.commandv('sub-reload',tostring(id))
        end
        candidate=current
    end)
    mp.set_property('user-data/enigmax-watch-srt','yes')
end)
