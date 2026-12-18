# Connect Google Calendar

The native package needs your own Google OAuth desktop client. If you prefer, paste a private HTTPS iCal link under **Settings → Meetings** instead.

1. [Create or select a Google Cloud project](https://console.cloud.google.com/projectcreate) and [enable the Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com).
2. Configure [Google Auth Platform](https://console.cloud.google.com/auth/overview) with an app name, support contact and audience. For an external test project, add your Google account as a test user. Include the read-only calendar events scope `https://www.googleapis.com/auth/calendar.events.readonly`.
3. [Create a client](https://console.cloud.google.com/auth/clients) of type **Desktop app** and download its JSON. Keep the file private.
4. Rename it to `google-client.json` and place it in `%LOCALAPPDATA%\Yappr` or your custom `YAPPR_DATA_DIR`. Quit Yappr from the tray and reopen it from Start. An environment override with `YAPPR_GOOGLE_CLIENT_ID` and optional `YAPPR_GOOGLE_CLIENT_SECRET` takes priority. Otherwise the app checks this file before any client beside the executable in `assets`. The packaging script excludes JSON from that folder.
5. In **Settings → Meetings**, click **Connect Google Calendar** and complete sign-in in your browser. Yappr reads primary calendar events and displays your account email. If Connect is missing, check the filename, folder and desktop client type.

Test access can expire. Reconnect if Google stops accepting the sign-in. **Disconnect** requests revocation and clears the saved token. A saved ICS link becomes active again when Google is disconnected. See [Security](../SECURITY.md) for permissions, storage and revocation.
