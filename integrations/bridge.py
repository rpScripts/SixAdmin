"""Optional local worker. Keep all integration credentials out of the game process."""
import asyncio
import json
import os
from http.cookiejar import CookieJar
from pathlib import Path
from urllib.request import build_opener, HTTPCookieProcessor, ProxyHandler, Request

import discord
from discord import app_commands
from discord.ext import tasks

BASE = "http://127.0.0.1:34120"
local = build_opener(ProxyHandler({}), HTTPCookieProcessor(CookieJar()))
state_file = Path("sixadmin-message-id")


def call(path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    return local.open(Request(BASE + path, data, {
        "Content-Type": "application/json", "X-SixAdmin": "1"
    }), timeout=8)


def snapshot():
    from urllib.error import HTTPError
    try:
        stream = call("/api/events")
    except HTTPError as exc:
        if exc.code != 401:
            raise
        call("/login", {"username": "bridge", "password": os.environ["SIXADMIN_BRIDGE_PASSWORD"]}).close()
        stream = call("/api/events")
    with stream:
        for line in stream:
            if line.startswith(b"data: ") and line.strip() != b"data:":
                value = json.loads(line[6:])
                if value.get("role") != "bridge":
                    raise RuntimeError("Expected bridge role")
                return value
    raise RuntimeError("Event stream ended")


def summary(state):
    return {"name": state["name"], "status": state["status"],
            "online": len(state["players"]), "slots": state["slots"], "restart": state["restart"]}


def notify(url, payload):
    if not url.startswith("https://"):
        raise ValueError("HTTPS required")
    with build_opener().open(Request(url, json.dumps(payload).encode(),
                                    {"Content-Type": "application/json"}), timeout=8):
        pass


def target(state, number, key):
    return next((p for p in state["players"] if p["id"] == number and p["key"] == key), None)


class Bridge(discord.Client):
    async def setup_hook(self):
        # Register individual commands. Do not bulk replace unrelated guild commands.
        for command in tree.get_commands():
            if command.name == "whitelist" and not os.getenv("SIXADMIN_MEMBER_ROLE"):
                continue
            await self.http.upsert_guild_command(self.application_id, guild.id, command.to_dict(tree))
        publish.start()


client = Bridge(intents=discord.Intents(guilds=True), allowed_mentions=discord.AllowedMentions.none())
tree = app_commands.CommandTree(client)
last = None


@tree.command(description="Show the online roster to staff")
async def players(interaction: discord.Interaction):
    if not authorized(interaction):
        return await interaction.response.send_message("Staff only.", ephemeral=True)
    await interaction.response.defer(ephemeral=True)
    try:
        state = await asyncio.to_thread(snapshot)
        lines = [f"#{p['id']}  {discord.utils.escape_markdown(p['name'])}  {p['key']}"
                 for p in state["players"]]
        await interaction.followup.send("\n".join(lines)[:1900] or "No players online.", ephemeral=True)
    except Exception:
        await interaction.followup.send("Roster unavailable.", ephemeral=True)


def authorized(interaction):
    return interaction.guild_id == guild.id and any(
        role.id == staff for role in getattr(interaction.user, "roles", [])
    )


@tree.command(description="Invite an online SixM player by number and matching short key")
async def invite(interaction: discord.Interaction, number: int, key: str):
    if not authorized(interaction):
        return await interaction.response.send_message("Staff only.", ephemeral=True)
    await interaction.response.defer(ephemeral=True)
    try:
        state = await asyncio.to_thread(snapshot)
        if not target(state, number, key):
            result = "Player changed. Check /players."
        else:
            body = {"kind": "command", "value": f"whitelist add #{number}", "key": key}
            response = await asyncio.to_thread(call, "/api/action", body)
            response.close()
            result = "Request sent. Check SixM for confirmation."
    except Exception:
        result = "Invitation unavailable."
    await interaction.followup.send(result, ephemeral=True)


@tree.command(description="Request a SixM invitation for your linked account")
async def whitelist(interaction: discord.Interaction):
    role = os.getenv("SIXADMIN_MEMBER_ROLE")
    if not role or interaction.guild_id != guild.id or not any(
            str(item.id) == role for item in getattr(interaction.user, "roles", [])):
        return await interaction.response.send_message("Member role required.", ephemeral=True)
    await interaction.response.defer(ephemeral=True)
    try:
        await asyncio.to_thread(snapshot)
        body = {"kind": "discord_invite", "value": str(interaction.user.id)}
        response = await asyncio.to_thread(call, "/api/action", body)
        response.close()
        result = "Request sent to SixM. Ask staff to confirm your invitation."
    except Exception:
        result = "Request unavailable. Ask staff to check your linked SixM account."
    await interaction.followup.send(result, ephemeral=True)


async def update_message(data):
    channel = await client.fetch_channel(int(os.environ["SIXADMIN_CHANNEL"]))
    if getattr(getattr(channel, "guild", None), "id", None) != guild.id:
        raise RuntimeError("Wrong guild")
    embed = discord.Embed(title=data["name"], description=data["status"], colour=0xff8426)
    embed.add_field(name="Players", value=f"{data['online']} / {data['slots']}")
    if data["restart"]:
        embed.add_field(name="Restart", value=f"<t:{data['restart']}:R>")
    if state_file.exists():
        try:
            await channel.get_partial_message(int(state_file.read_text())).edit(embed=embed)
            return
        except discord.NotFound:
            pass
    message = await channel.send(embed=embed)
    state_file.write_text(str(message.id))


@tasks.loop(seconds=30)
async def publish():
    global last
    try:
        data = summary(await asyncio.to_thread(snapshot))
        if last == data:
            return
        if os.getenv("SIXADMIN_DISCORD_TOKEN"):
            await update_message(data)
        if url := os.getenv("SIXADMIN_WEBHOOK"):
            await asyncio.to_thread(notify, url, data)
        last = data
    except Exception as exc:
        print("Status update failed:", type(exc).__name__, flush=True)


@publish.before_loop
async def wait_ready():
    if os.getenv("SIXADMIN_DISCORD_TOKEN"):
        await client.wait_until_ready()


async def webhooks_only():
    await publish.start()


if __name__ == "__main__":
    if token := os.getenv("SIXADMIN_DISCORD_TOKEN"):
        guild = discord.Object(id=int(os.environ["SIXADMIN_GUILD"]))
        staff = int(os.environ["SIXADMIN_STAFF_ROLE"])
        client.run(token, log_handler=None)
    elif os.getenv("SIXADMIN_WEBHOOK"):
        asyncio.run(webhooks_only())
    else:
        raise SystemExit("Set SIXADMIN_WEBHOOK or configure a dedicated Discord bot.")
