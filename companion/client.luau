-- Stock commands apply the game server's access and movement policies.
local targets, selected = {}, nil
local function page(rows)
    ui.page({title="SixAdmin",rows=rows})
end
local function reset()
    targets = {}
    page({
        {id="roster",label="Players",admin=true},
        {id="fix",label="Repair my car",admin=true},
        {id="flip",label="Flip my car",admin=true},
        {id="car",label="Spawn default car",admin=true},
        {id="dv",label="Remove my car",admin=true}
    })
end
on("resource_started", reset)
net.on("sixadmin:roster", function(list)
    targets = {}
    local rows = {{id="back",label="Back",admin=true}}
    for _,p in list do
        local key = "p" .. p.id
        targets[key] = p.id
        table.insert(rows,{id=key,label="#" .. p.id .. " " .. p.name,admin=true})
    end
    page(rows)
    ui.notify("Reopen SixAdmin to select a player.")
end)
on("menu_select", function(key)
    if key == "roster" then execute("sa_roster")
    elseif key == "back" then selected=nil reset()
    elseif targets[key] then
        selected = targets[key]
        page({{id="back",label="Cancel",admin=true},
              {id="goto" .. selected,label="Go to #" .. selected,admin=true},
              {id="bring" .. selected,label="Invite #" .. selected .. " here",admin=true}})
        ui.notify("Reopen SixAdmin to confirm.")
    elseif selected and (key=="goto" .. selected or key=="bring" .. selected) then
        execute((if key=="goto" .. selected then "goto" else "bring") .. " #" .. selected)
        selected=nil
        reset()
    elseif key=="car" or key=="fix" or key=="flip" or key=="dv" then execute(key) end
end)
