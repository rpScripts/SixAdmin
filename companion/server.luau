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
