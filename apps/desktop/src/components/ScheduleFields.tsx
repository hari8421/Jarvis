import { recurrenceHint, schedulePreview, toDateTimeLocal } from "../lib/format";

interface Props {
  idPrefix: string;
  due: string;
  recurrence: string;
  disabled?: boolean;
  onDueChange: (value: string) => void;
  onRecurrenceChange: (value: string) => void;
  onSubmit?: () => void;
}

function fromNow(minutes: number): string {
  const date = new Date(Date.now() + minutes * 60_000);
  // datetime-local defaults to minute precision, so round up instead of
  // truncating seconds into a due time that has already passed.
  if (date.getSeconds() > 0) date.setMinutes(date.getMinutes() + 1);
  date.setSeconds(0, 0);
  return toDateTimeLocal(date);
}

function tomorrowAt(hour: number): string {
  const date = new Date();
  date.setDate(date.getDate() + 1);
  date.setHours(hour, 0, 0, 0);
  return toDateTimeLocal(date);
}

export function ScheduleFields({
  idPrefix,
  due,
  recurrence,
  disabled,
  onDueChange,
  onRecurrenceChange,
  onSubmit,
}: Props) {
  const dueId = `${idPrefix}-due`;
  const repeatId = `${idPrefix}-repeat`;
  const repeatHint = recurrenceHint(recurrence);

  return (
    <div className="schedule-block">
      <div className="schedule-grid">
        <label htmlFor={dueId}>When (optional)</label>
        <input
          id={dueId}
          aria-label={`${idPrefix} due time`}
          type="datetime-local"
          value={due}
          disabled={disabled}
          onChange={(event) => onDueChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") onSubmit?.();
          }}
        />
        <label htmlFor={repeatId}>Repeat (optional)</label>
        <input
          id={repeatId}
          aria-label={`${idPrefix} repeat schedule`}
          value={recurrence}
          disabled={disabled}
          placeholder="every 15mins, hourly, daily…"
          onChange={(event) => onRecurrenceChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") onSubmit?.();
          }}
        />
      </div>
      <div className="preset-row" aria-label="Schedule presets">
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onDueChange(fromNow(1))}
        >
          In 1m
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onDueChange(fromNow(5))}
        >
          In 5m
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onDueChange(fromNow(10))}
        >
          In 10m
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onDueChange(fromNow(60))}
        >
          In 1h
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onDueChange(tomorrowAt(9))}
        >
          Tomorrow 9 AM
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => {
            onDueChange(tomorrowAt(9));
            onRecurrenceChange("daily");
          }}
        >
          Daily 9 AM
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("every minute")}
        >
          Every minute
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("every 5 minutes")}
        >
          Every 5m
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("every 15 minutes")}
        >
          Every 15m
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("every hour")}
        >
          Hourly
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("daily")}
        >
          Daily
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("weekly")}
        >
          Weekly
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => onRecurrenceChange("monthly")}
        >
          Monthly
        </button>
        <button
          type="button"
          className="chip chip-quiet"
          disabled={disabled}
          onClick={() => {
            onDueChange("");
            onRecurrenceChange("");
          }}
        >
          Clear
        </button>
      </div>
      <p className="schedule-preview" aria-live="polite">
        {schedulePreview(due, recurrence)}
      </p>
      {repeatHint && (
        <p className="schedule-hint" role="status">
          {repeatHint}
        </p>
      )}
    </div>
  );
}
