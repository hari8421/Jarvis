# Agent protocol

The local model receives a system prompt (including the current Unix time so it can resolve one-off schedules) and the tool registry as native function definitions. Repeating phrases are passed through to Rust and parsed locally. Ollama and LM Studio both expose a function-calling API; the agent reads `tool_calls` from the completion and runs up to four rounds per user message.

## Response formats

Final answer — plain assistant text:

```text
You have 3 tasks today. The most important one is "Finish Jarvis scaffold".
```

Tool call — a function call emitted by the runner. One-off schedules use Unix seconds, not RFC 3339:

```json
{"name":"add_task","arguments":{"title":"Review PR","due_at":1795807862}}
```

For a repeat schedule, pass the user's phrase in `recurrence`. The backend normalizes it and advances `due_at` after every occurrence:

```json
{"name":"set_reminder","arguments":{"message":"Hydrate","recurrence":"every one hour"}}
```

For relative one-off schedules the model can pass `due_in_seconds`, `due_in_minutes`, or `when` (`"in 5 minutes"`, `"after 10m"`, `"1 hour 30 minutes from now"`). A one-off phrase must not be put in `recurrence`; the backend also detects that mistake and converts it to a due time. Multiple calls in one turn are supported; the agent loop runs again after each read-only tool result.

## Tool registry

| Tool | Mutation? | Arguments | Result |
| --- | --- | --- | --- |
| `list_tasks` | no | `{}` | Open tasks with due dates |
| `get_news` | no | `{"limit": 8}` | Top tech stories |
| `scrape_url` | no | `{"url": "https://..."}` | Title, description, readable text |
| `system_info` | no | `{}` | OS, arch, hostname, memory (non-sensitive) |
| `add_task` | **yes** | `{"title": "...", "notes": "...", "due_at": 1795807862?, "due_in_seconds": 25?, "due_in_minutes": 5?, "when": "in 5 minutes"?, "recurrence": "every 2 days?"}` | Requires confirmation; due/repeating item walks the dock |
| `complete_task` | **yes** | `{"id": "uuid"}` | Requires confirmation |
| `set_reminder` | **yes** | `{"message": "...", "due_at": 1795807862?, "due_in_seconds": 25?, "due_in_minutes": 5?, "when": "in 5 minutes"?, "task_id": "uuid?", "recurrence": "monthly?"}` | Requires confirmation; due/repeating item walks the dock |
| `open_url` | **yes** | `{"url": "https://..."}` | Requires confirmation |

## Confirmation flow

When the model requests a mutating tool, the service:

1. Validates arguments.
2. Creates a `PendingAction` with a UUID and 5-minute expiry.
3. Returns to the UI:

```json
{
  "role": "assistant",
  "content": "I can set that reminder. Please confirm.",
  "action_required": {
    "id": "b3f1...",
    "tool": "set_reminder",
    "description": "Set reminder 'Standup' for 2026-11-28T09:00:00Z"
  }
}
```

The UI renders **Approve** / **Deny**. Approval calls `approve_action(id)`; denial calls `deny_action(id)`.

## System prompt contract

The prompt tells the model:

- Be concise and practical.
- Prefer the user's local data over guessing.
- Use tools when needed; never invent tool results.
- Never claim an action succeeded before confirmation.
- Ask for clarification when a mutating request is ambiguous.
- Convert one-off schedules to `due_in_minutes`, `when`, `due_at`, or `due_in_seconds` using the supplied current time. Never use `recurrence` for `in N minutes`.
- Pass repeating phrases verbatim in `recurrence`: `every 15 minutes`, `hourly`, `daily`, `weekly`, `monthly`, `yearly`, `every other month`, and similar intervals. If a repeat also has a start time, also compute `due_at`.

## Streaming

Disabled in Phase 1. Responses are complete JSON/text payloads. Streaming can be added later by switching `chat()` to SSE and keeping the same final payload shape.
