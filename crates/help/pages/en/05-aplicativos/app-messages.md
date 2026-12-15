# Messages
Messages is a chat app that uses IRC: public rooms (channels) and private conversations. Open it from Quick Search (Super+Space) or from All Apps.
## Getting started
- The first time, the Chat account (IRC) sheet appears. It comes ready with Libera.Chat, which is open and free, on port 6697 and with Secure connection (TLS).
- Choose an Alias, write in Channels the channels you want to join (for example #debian) and click Connect.
## Chatting
- On the side are the server (with its messages), the channels and the private conversations, with the number of unread messages.
- Write at the bottom and press Enter. Your messages appear on the right, in blue; the others' appear on the left.
- The + button (or Conversation ▸ New Conversation…, Ctrl+N) opens a channel (#name) or a conversation with someone (their alias).
- Close Conversation (Ctrl+W) leaves the channel or closes the chosen conversation.
- A private message, or one with your alias, that arrives while the window is behind the others becomes a notification in the notification center.
## Commands
These commands are typed in the message field:
- /join #channel joins a channel.
- /part leaves the channel in use.
- /msg alias text sends a private message.
- /me action tells what you are doing.
- /nick new changes your alias.
## Shortcuts
- Ctrl+N: New Conversation…
- Ctrl+W: Close Conversation.
- Ctrl+R: Reconnect.
## Settings
- The Account… button (or Conversation ▸ Account…) changes the server, the port, the alias, the name and the channels.
- The account is stored in ~/.config/glove/messages.toml.
## Limits
- Messages speaks only IRC, with one server at a time.
- It does not store the password of a registered alias.
