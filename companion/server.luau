-- Console only. Never accept a target supplied by a network event.
register_command("sa_notice", function(src,args)
    if src ~= 0 then return end
    local id = tonumber(args[1])
    local p = id and player(id)
    if not p or string.sub(p.key,1,8) ~= args[2] then
        print("SixAdmin notice rejected: player changed")
        return
    end
    local warning = args[3] == "warn"
    notice(id, (if warning then "Warning: " else "Staff: ") .. table.concat(args," ",4))
    print("SixAdmin notice sent to #" .. id)
    if warning then emit("sixadmin:warning",id) end
end, {restricted=true})
register_command("sa_roster", function(src)
    if src == 0 or not is_admin(src) then return end
    local list = {}
    for _,p in players() do
        if p.id ~= src and #list < 95 then
            table.insert(list,{id=p.id,name=p.name})
        end
    end
    net.emit(src,"sixadmin:roster",list)
end, {restricted=true})
register_command("sa_restart", function(src,args)
    if src == 0 then emit("sixadmin:restart",tonumber(args[1]) or 0) end
end, {restricted=true})

-- Only use server-supplied player records. Never send full identifiers.
local function send(kind, p, data)
    data.kind = kind
    data.id = p.id
    data.key = string.sub(p.key, 1, 8)
    print("SA4 " .. json.encode(data))
end

set_interval(2000, function()
    for _,p in players() do
        if p.pos then
            send("position", p, {x=p.pos.x, y=p.pos.y, z=p.pos.z, zone=p.zone})
        end
    end
end)

local reported = {}
on("player_left", function(p) reported[p.id] = nil end)
register_command("report", function(src, args)
    if src == 0 then return end
    local p = player(src)
    if not p then return end
    local text = table.concat(args, " "):gsub("%c", " "):match("^%s*(.-)%s*$")
    if text == "" or #text > 240 then
        notice(src, "Usage: /report <message> (up to 240 bytes)")
        return
    end
    if reported[src] and now() - reported[src] < 30 then
        notice(src, "Please wait 30 seconds between reports.")
        return
    end
    reported[src] = now()
    send("report", p, {name=p.name, text=text})
    notice(src, "Report submitted to server staff.")
end, {help="Report an issue to server staff", usage="/report <message>"})

on("player_died", function(p, death)
    send("death", p, {killer=death.killer})
end)
on("player_respawned", function(p)
    send("respawn", p, {})
end)
