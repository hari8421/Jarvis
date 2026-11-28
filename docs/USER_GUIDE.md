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
5. When a reminder fires, a scheduled task becomes due, or a repeating schedule reaches its next occurrence, the avatar walks across the bottom of the screen carrying the message.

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

```text
Remind me to hydrate every one hour.
```

```text
Set a monthly reminder to reconcile expenses.
```

```text
Add "review goals" to my tasks yearly.
```

For the scheduling examples, Jarvis will show an **Approve / Deny** card before doing anything.

## Managing confirmations

Pending actions expire after 5 minutes. You can review them in **Chat → Pending** in the dashboard or on the Android app. Denying removes the proposal without side effects.

## Reminders

Reminders are delivered through the desktop notification system and a short native chime. When one fires, the avatar walks across the bottom of the screen with the reminder text in a bubble. Repeating reminders stay scheduled and advance to their next occurrence automatically. Use **Settings → Notification sound** to mute the chime while keeping visual notifications. On Android, the companion app creates a notification channel and re-arms reminders after reboot. Enable notification permission when prompted.

## Walking avatar and schedules

The avatar lives in the bottom dock. It walks from left to right across the strip just above the dock when either of these happens:

- a **reminder** becomes due (created in chat, in **Reminders**, or through the bridge)
- a **scheduled task** becomes due (set with a due time in **Tasks**, or by telling Jarvis in chat)

Each walk shows a bubble with the reminder/task text. A one-off item is announced once; a repeating item walks again at every new occurrence. You can preview the animation with **Settings → Test walk** or:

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

For a repeating schedule, add a repeat phrase in chat or in the **Repeat (optional)** field in **Tasks** or **Reminders**. Supported forms include:

| Say or enter | Result |
| --- | --- |
| `every minute`, `minutely` | Every minute |
| `every one hour`, `hourly` | Every hour |
| `every 5 minutes`, `every 15 minutes`, `every half hour` | Fixed sub-hour intervals |
| `every 15mins`, `every 15m`, `15mins`, `5m`, `every 2hrs`, `every 30s` | Shorthand intervals — spacing and capitals don't matter |
| `daily`, `weekly`, `everyday` | Once per day or week |
| `monthly`, `quarterly`, `yearly`, `annually`, `every 3mo` | Calendar months/years |
| `every 3 days`, `every other week`, `every 2 months`, `repeat every 10 minutes` | Arbitrary intervals |

Unrecognized repeat text shows an inline hint before you submit, and the scheduler replies with example phrases instead of a bare error. For one-off timing, say `in 5 minutes`, `after 10m`, or `1 hour 30 minutes from now`. JARVIS converts those phrases to a due time instead of a recurrence, so they fire once. The schedule fields also have presets for `In 1m`, `In 5m`, `Every minute`, `Every 5m`, and `Every 15m`.

An optional due time sets the first occurrence; without one, the first occurrence is one interval from now. If the app is closed when an occurrence passes, the schedule jumps to the next future occurrence instead of replaying every missed one.

For requests that need an answer each time, tell JARVIS:

> Can you get me the best stocks to buy in India every 5 minutes?

Request-like titles are saved as **agent tasks**. When they come due, JARVIS uses read-only tools (web search, page fetch, weather, news, and local lists) to produce the answer, saves it under the task, appends it to chat, walks the dock, and sends a notification. Agent tasks never create, change, delete, or open anything in the background. In **Tasks**, the “JARVIS answers this on schedule” checkbox lets you override the automatic detection; a plain checklist task only notifies.

Every task and reminder has a **Delete** button, including completed tasks and delivered reminders. Deleting a task also removes reminders attached to it. You can ask the agent to delete by name as well; it will list matching items, propose the delete, and wait for your approval. **Clear** in the Agent header resets the visible conversation and pending attachments without changing pending approvals.

## Attachments and file analysis

Use the 📎 button in the chat composer, or drop files onto the chat panel. Up to five files, 10 MB each, can be analyzed per message. JARVIS extracts readable text locally from:

- text, Markdown, JSON, CSV, TSV, logs, XML, HTML, and common source/code files
- PDF files with selectable text
- DOCX documents

Extracted text is capped at 12,000 characters and shown as an untrusted context block to the local model, with a note when it was truncated. Image attachments are shown as metadata; inspecting image pixels requires a vision-capable local model. Nothing is uploaded to a remote service.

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
2. In dashboard **Settings**, enable **Bridge → Expose on LAN** and restart the desktop app.
3. Copy the generated **Bridge pairing token** from desktop Settings.
4. In Android **Settings**, set the bridge URL, e.g. `http://192.168.1.20:17890`, paste the token, and tap **Save token**.
5. Tap **Test connection**. You should see `Connected`.

> Keep JARVIS on a trusted Wi-Fi network. LAN clients without the pairing token cannot use the bridge API.
