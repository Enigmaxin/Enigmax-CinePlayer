local mp=require 'mp'
local json=require 'mp.utils'
local step=0
local oldWidth=0
local trace={}
local function input(s,key)
    mp.commandv('script-message-to',s.client,'popup-input',key)
end
mp.observe_property('user-data/enigmax-popup-state','native',function(_,v)
    if not v or v=='' then return end
    local s=json.parse_json(v)
    if not s then return end
    table.insert(trace,{s.w,s.h,s.selected,s.offset,s.visible})
    mp.set_property('user-data/enigmax-resize-trace',json.format_json(trace))
    if step==0 and s.depth==1 then
        step=1
        input(s,'enter')
    elseif step==1 and s.depth==2 and s.selected==114 then
        step=2
        oldWidth=s.w
        mp.set_property_number('window-scale',0.37)
    elseif step==2 and s.w~=oldWidth and s.selected==114 and s.offset<=114 and s.offset+s.visible>114 then
        step=3
        oldWidth=s.w
        mp.set_property_number('window-scale',0.61)
    elseif step==3 and s.w~=oldWidth and s.selected==114 then
        step=4
        input(s,'next')
    elseif step==4 and s.selected==115 and s.offset<=115 and s.offset+s.visible>115 then
        step=5
        mp.add_timeout(0.25,function()
            mp.commandv('screenshot-to-file',mp.get_property_native('user-data/enigmax-resize-output')..'/ou-resized.png','window')
            input(s,'enter')
        end)
    end
end)
mp.commandv('script-message','resize-ready')
