"""The synthetic account and pictures the runtime traces use.

Everything comes from a fixed seed, so two runs, on any machine, see the same
chats. Bump VERSION when the account changes: reports from different
versions are not compared.
"""

import json
import pathlib
import random
import struct
import zlib

VERSION = 1
SEED = 20261227
CHATS = 60
MESSAGES = 60
DATE = 1_790_000_000
# When TDLib says it is online, after the chats: the launch must not need it.
NETWORK_MS = 250
FIRST_CHAT = 20_001
# The launch link's chat: opened by the launch itself, as a click would.
LINK = "tg://resolve?domain=perfchat"

WORDS = (
    "window morning the quick sketch of a longer train report and coffee "
    "before nine tomorrow maybe"
).split()


def _formatted(text):
    return {"@type": "formattedText", "text": text, "entities": []}


def _message(chat, number, rng):
    text = " ".join(rng.choice(WORDS) for _ in range(rng.randint(3, 50)))
    return {
        "@type": "message",
        # TDLib's own numbering: server messages are multiples of 2^20.
        "id": number << 20,
        "chat_id": chat,
        "sender_id": {"@type": "messageSenderUser", "user_id": chat},
        "is_outgoing": False,
        "date": DATE + number * 40,
        "content": {"@type": "messageText", "text": _formatted(text)},
    }


def _user(chat, index):
    return {
        "@type": "user",
        "id": chat,
        "first_name": f"Chat {index + 1}",
        "last_name": "",
        "phone_number": "",
        "status": {"@type": "userStatusEmpty"},
        "type": {"@type": "userTypeRegular"},
        "have_access": True,
    }


def tdlib_script():
    """The lines scripts/perf/fake_tdjson.rs answers from."""
    rng = random.Random(SEED)
    lines = []

    def add(when, value):
        lines.append(f"{when}\t{json.dumps(value, separators=(',', ':'))}")

    me = _user(10_000, -1)
    me["first_name"] = "Me"
    add("ready", {"@type": "updateOption", "name": "my_id",
                  "value": {"@type": "optionValueInteger", "value": "10000"}})
    add("ready", {"@type": "updateUser", "user": me})
    add("ready", {"@type": "updateConnectionState", "state": {"@type": "connectionStateConnecting"}})
    add("ready", {"@type": "updateAuthorizationState",
                  "authorization_state": {"@type": "authorizationStateReady"}})
    add("answer:getMe", me)
    add(f"later:{NETWORK_MS}",
        {"@type": "updateConnectionState", "state": {"@type": "connectionStateReady"}})
    for index in range(CHATS):
        chat = FIRST_CHAT + index
        messages = [_message(chat, number, rng) for number in range(1, MESSAGES + 1)]
        newest = messages[-1]
        position = {"@type": "chatPosition", "list": {"@type": "chatListMain"},
                    "order": str(1_000_000 - index), "is_pinned": False}
        entry = {
            "@type": "chat", "id": chat, "title": f"Chat {index + 1}",
            "type": {"@type": "chatTypePrivate", "user_id": chat},
            "unread_count": 0,
            "last_read_inbox_message_id": newest["id"],
            "last_read_outbox_message_id": newest["id"],
            "positions": [], "chat_lists": [],
        }
        add("load", {"@type": "updateUser", "user": _user(chat, index)})
        add("load", {"@type": "updateNewChat", "chat": entry})
        add("load", {"@type": "updateChatLastMessage", "chat_id": chat,
                     "last_message": newest, "positions": [position]})
        add(f"answer:getChat:{chat}", entry)
        add(f"answer:getUser:{chat}", _user(chat, index))
        add(f"answer:getChatHistory:{chat}",
            {"@type": "messages", "total_count": len(messages), "messages": messages[::-1]})
        if index == 0:
            add("answer:searchPublicChat", entry)
            add("answer:getInternalLinkType", {
                "@type": "internalLinkTypePublicChat", "chat_username": "perfchat",
                "draft_text": "", "open_profile": False})
    return "\n".join(lines) + "\n"


def _png(width, height, rows):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b""))


def write_pictures(folder, count=24, width=800, height=600):
    """Different pictures of a photo's size: each is decoded and uploaded."""
    folder = pathlib.Path(folder)
    for number in range(count):
        rng = random.Random(SEED + number)
        # A band of noise per eight rows keeps the decoder honest and the
        # files cheap to make.
        bands = [rng.randbytes(width * 3) for _ in range(8)]
        rows = b"".join(b"\x00" + bands[(row // 8 + number) % 8] for row in range(height))
        (folder / f"photo-{number}.png").write_bytes(_png(width, height, rows))
