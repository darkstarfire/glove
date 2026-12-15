# Mail
Mail reads and sends email through your account (IMAP to read and SMTP to send, with a secure connection). Open it from the Mail icon in the Dock or from Quick Search (Super+Space).
## The window
- On the left are the accounts and the mailboxes of each one: Inbox, Sent, Drafts, Junk, Trash and the other folders on the server.
- In the middle is the list of messages, with the columns From, Subject and Date. The dot marks an unread message, the flag a flagged one, the arrow one already replied to and the paperclip one with an attachment.
- The chosen message appears below the list. The View menu changes this: Message Below the List, Message Beside the List or Message in a Separate Window. Drag the divider to give more room to the list or to the message.
- The Search field, at the top, shows only the messages with the text in the subject, the sender or the recipient.
- The footer shows what Mail is doing and error warnings.
## Getting started: the account
- The first time, the Mail Accounts window asks for your full name, your email and your password. The servers of the common providers (Gmail, Outlook, Yahoo, UOL, Terra) are filled in automatically when you type the email.
- To add another account later: File ▸ Accounts… (Ctrl+comma) and New Account…
- Check Input (IMAP), Output (SMTP), User and Password and click Save: Mail tests the incoming server before keeping the account.
- If the test fails and you are sure about the details, Save Anyway keeps the account all the same.
- Remove takes the account off this computer. The messages stay on the server; only the local copy and the settings go away.
## App password (Gmail, Yahoo and iCloud)
- Gmail, Yahoo and iCloud do not accept your normal account password in apps like Mail. An app password goes in its place: a 16-letter password made just for this app, which you can delete whenever you want without changing your account password.
- To create an app password, the account must have two-step verification turned on.
- Google shows the password in groups (abcd efgh ijkl mnop). You can paste it with the spaces: Mail removes them by itself.
- When one of these providers refuses the login, the Mail Accounts window shows the Create App Password… button, which opens the right page in the browser.
- Gmail: turn on two-step verification at myaccount.google.com ▸ Security and create the password at myaccount.google.com/apppasswords (give it any name, such as Glove). Use the full email in the User field. Servers: imap.gmail.com, port 993, and smtp.gmail.com, port 465.
- Yahoo: at login.yahoo.com ▸ Account security ▸ Generate app password. Servers: imap.mail.yahoo.com (993) and smtp.mail.yahoo.com (465).
- iCloud: at account.apple.com ▸ Sign-In and Security ▸ App-Specific Passwords. The user is your iCloud email. Servers: imap.mail.me.com (993) and smtp.mail.me.com (587).
## Reading
- Click a message to read it. The ↑ and ↓ arrows go to the previous and the next one.
- Double-click, Enter or Ctrl+O open the message in a separate window.
- Images from outside come blocked, so the sender can't tell that you opened the message. Load Images shows the ones in that message.
- Attachments have a Save button, which keeps the file in the Downloads folder.
- Get Mail (Ctrl+Shift+N) fetches new messages; Mail also checks by itself every 5 minutes.
- Messages you have already opened are kept on the computer and can be read without a network.
- Delete or Backspace sends the chosen message to the Trash.
## Writing
- New Message (Ctrl+N), Reply (Ctrl+R), Reply All (Ctrl+Shift+R) and Forward (Ctrl+Shift+F) open a writing window, with To:, Cc: and Subject.
- Attach File… (Ctrl+Shift+A) adds a file of up to 25 MB.
- Send is Ctrl+Shift+D (or Ctrl+Enter).
- When you close the window with text written in it, Mail asks if it can discard the message.
## Shortcuts
- Ctrl+N: New Message.
- Ctrl+Shift+A: Attach File…
- Ctrl+Shift+D or Ctrl+Enter: Send.
- Ctrl+comma: Accounts…
- Ctrl+P: Print…
- Ctrl+W: Close Window.
- Ctrl+O or Enter: Open in a Separate Window.
- Ctrl+Shift+N: Get New Mail.
- Ctrl+R: Reply.
- Ctrl+Shift+R: Reply All.
- Ctrl+Shift+F: Forward.
- Ctrl+Shift+U: Mark as Read/Unread.
- Ctrl+Shift+L: Mark as Flagged.
- Delete or Backspace: Delete.
- ↑ and ↓: previous and next message.
## Settings
- The accounts are in File ▸ Accounts… (Ctrl+comma).
- The way the message is shown is in the View menu and is remembered, along with the position of the divider.
- The password is stored only for you, in ~/.config/glove/mail.toml.
- The Help menu opens Mail Help and the topic Accounts and App Passwords.
## Limits and problems
- Outlook and Hotmail: for personal accounts, Microsoft now requires signing in through its own page, and Mail does not support that kind of sign-in yet: these accounts may not work.
- User or password refused: check the full email in the User field and, on Gmail, Yahoo and iCloud, use the app password, not the account password.
- Could not connect: check the internet, the server name and the port (993 for incoming; 465 or 587 for outgoing).
