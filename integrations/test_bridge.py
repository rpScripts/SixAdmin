"""Offline checks. No Discord connection or real webhook is used."""
import unittest
from types import SimpleNamespace
from unittest.mock import AsyncMock, patch
from integrations import bridge


class WorkerTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        bridge.guild = SimpleNamespace(id=12)
        bridge.staff = 34
        self.interaction = SimpleNamespace(
            guild_id=12, user=SimpleNamespace(roles=[SimpleNamespace(id=34)]),
            response=AsyncMock(), followup=AsyncMock())
        self.state = dict(name="QA", status="Running", restart=None, slots=5,
                          players=[dict(id=8, name="Test", key="abcd1234")])

    def test_summary(self):
        self.assertEqual(bridge.summary(self.state),
                         dict(name="QA", status="Running", restart=None, slots=5, online=1))
        self.assertTrue(bridge.client.intents.guilds)
        self.assertFalse(bridge.client.intents.message_content)

    async def test_roles(self):
        self.interaction.guild_id = 13
        self.assertFalse(bridge.authorized(self.interaction))
        self.interaction.guild_id = 12
        self.interaction.user.roles = []
        with patch.object(bridge, "snapshot") as read:
            await bridge.players.callback(self.interaction)
            read.assert_not_called()

    async def test_invite(self):
        with patch.object(bridge, "snapshot", return_value=self.state), patch.object(bridge, "call") as call:
            await bridge.invite.callback(self.interaction, 8, "wrong")
            call.assert_not_called()
            await bridge.invite.callback(self.interaction, 8, "abcd1234")
            call.assert_called_once_with("/api/action", dict(
                kind="command", value="whitelist add #8", key="abcd1234"))

    async def test_member_request(self):
        self.interaction.user.id = 12345
        with patch.object(bridge, "snapshot", return_value=self.state), patch.object(bridge, "call") as call, \
                patch.dict(bridge.os.environ, {"SIXADMIN_MEMBER_ROLE": "34"}):
            await bridge.whitelist.callback(self.interaction)
            call.assert_called_once_with("/api/action", {"kind": "discord_invite", "value": "12345"})
            self.interaction.user.roles = []
            await bridge.whitelist.callback(self.interaction)
            self.assertEqual(call.call_count, 1)

    async def test_changed_only(self):
        bridge.last = None
        with patch.object(bridge, "snapshot", return_value=self.state), \
                patch.dict(bridge.os.environ, {"SIXADMIN_WEBHOOK": "https://example.invalid", "SIXADMIN_DISCORD_TOKEN": ""}), \
                patch.object(bridge, "notify") as notify:
            await bridge.publish()
            await bridge.publish()
            notify.assert_called_once_with("https://example.invalid", bridge.summary(self.state))
