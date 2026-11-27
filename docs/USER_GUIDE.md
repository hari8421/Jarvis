# User guide

## Daily flow

1. Jarvis launches at login and shows a slim dock at the bottom center.
2. Every `pulse_seconds` it rotates through a card:
   - **Task** — next due or most relevant open task
   - **Learning** — a short prompt to study or practice
   - **News** — one high-signal tech headline
   - **System** — quick machine snapshot and app status
3. Click the dock (or press `⌘/Ctrl + Shift + J`) to open the dashboard.
4. Ask Jarvis naturally in chat. It can read local data and the web, then propose actions.
5. When a reminder fires or a scheduled task becomes due, the avatar walks across the bottom of the screen carrying the message.

## Example prompts

```text
What should I work on next?
```

```text
Summarize the top AI stories today.
```

```text
Read https://example.com/article and explain it in 5 bullets.
```

```text
Remind me to review the deploy checklist at 4 PM.
```

```text
Add "write weekly review" to my tasks for Friday.
```

For the last two, Jarvis will show an **Approve / Deny** card before doing anything.

## Managing confirmations

Pending actions expire after 5 minutes. You can review them in **Chat → Pending** in the dashboard or on the Android app. Denying removes the proposal without side effects.

## Reminders

Reminders are delivered through the desktop notification system. When one fires, the avatar walks across the bottom of the screen with the reminder text in a bubble. On Android, the companion app creates a notification channel and re-arms reminders after reboot. Enable notification permission when prompted.

## Walking avatar and schedules

The avatar lives in the bottom dock. It walks from left to right across the strip just above the dock when either of these happens:

- a **reminder** becomes due (created in chat, in **Reminders**, or through the bridge)
- a **scheduled task** becomes due (set with a due time in **Tasks**, or by telling Jarvis in chat)

Each walk shows a bubble with the reminder/task text, and a due task is announced only once. You can preview the animation with **Settings → Test walk** or:

```bash
curl -X POST http://127.0.0.1:17890/api/walk \
  -H 'content-type: application/json' \
  -d '{"message":"Previewing the walk","kind":"test"}'
```

To schedule a task in chat, say something like:

```text
Add "review PRs" to my tasks for 4:30 PM.
```

Jarvis computes the Unix timestamp from the current machine time, asks for approval, and the avatar walks at 4:30 PM once you approve. You can also set a due time directly in **Tasks → Schedule**.

## Local model selection

Jarvis probes Ollama (`:11434`) and LM Studio (`:1234`). For LM Studio it reads the native `/api/v1/models` endpoint to find the model with a loaded instance and selects it automatically — for example `qwen/qwen3.5-9b`. In **Settings → Model override** you can pin a different model or leave it on **Auto (loaded model)**. The chat model picker shows a `· loaded` marker next to the active model.

## Keyboard shortcut

| Shortcut | Action |
| --- | --- |
| `⌘/Ctrl + Shift + J` | Show/hide dashboard |
| `Esc` in dashboard | Return focus to dock |

## Offline behavior

- Chat needs Ollama or LM Studio running.
- Tasks and reminders work without internet.
- News and scraping need internet; failures are reported as cards rather than crashes.

## Android companion

1. Start the desktop app.
2. In dashboard **Settings**, enable **Bridge → Expose on LAN**.
3. In Android **Settings**, set the bridge URL, e.g. `http://192.168.1.20:17890`.
4. Tap **Test connection**. You should see `ok`.

> Keep JARVIS on a trusted Wi-Fi network until pairing-token auth lands in Phase 2.
