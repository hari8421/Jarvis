package com.jarvis.companion.notifications

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import com.jarvis.companion.JarvisApp
import com.jarvis.companion.data.JarvisDatabase
import com.jarvis.companion.data.ReminderEntity
import com.jarvis.companion.data.toEntity
import java.time.Duration
import java.time.Instant
import java.util.concurrent.TimeUnit

class ReminderWorker(
    context: Context,
    params: WorkerParameters,
) : CoroutineWorker(context, params) {

    override suspend fun doWork(): Result {
        val id = inputData.getString(KEY_ID) ?: return Result.failure()
        val title = inputData.getString(KEY_TITLE) ?: "Jarvis reminder"
        val body = inputData.getString(KEY_BODY) ?: "You have a reminder due."
        val currentDue = inputData.getString(KEY_REMIND_AT)
        val recurring = !inputData.getString(KEY_RECURRENCE).isNullOrBlank()
        val enabled = (applicationContext as? JarvisApp)
            ?.settingsStore?.settings?.value?.notificationsEnabled ?: true
        if (enabled) Notifications.show(applicationContext, id.hashCode(), title, body)

        // Repeating reminders stay undelivered on the desktop bridge, with due_at
        // advanced to the next occurrence. Refresh from the bridge and re-arm.
        if (recurring && currentDue != null) {
            val app = applicationContext as? JarvisApp
            val updated = app?.let {
                runCatching { it.repository.reminders() }
                    .getOrNull()
                    ?.firstOrNull { reminder -> reminder.id == id }
            }
            if (updated != null && !updated.delivered && updated.remindAt != currentDue) {
                val nextDue = runCatching { Instant.parse(updated.remindAt) }.getOrNull()
                if (nextDue != null) {
                    val delay = maxOf(0L, Duration.between(Instant.now(), nextDue).toMillis())
                    enqueue(applicationContext, updated.toEntity(), delay)
                    return Result.success()
                }
            }
        }

        JarvisDatabase.get(applicationContext).reminderDao().markDelivered(id)
        return Result.success()
    }

    companion object {
        const val KEY_ID = "reminder_id"
        const val KEY_TITLE = "reminder_title"
        const val KEY_BODY = "reminder_body"
        const val KEY_REMIND_AT = "reminder_due"
        const val KEY_RECURRENCE = "reminder_recurrence"
        const val TAG = "jarvis_reminder"

        fun enqueue(context: Context, reminder: ReminderEntity, delayMillis: Long) {
            val input = workDataOf(
                KEY_ID to reminder.id,
                KEY_TITLE to reminder.title,
                KEY_BODY to "Reminder due at ${reminder.remindAt}",
                KEY_REMIND_AT to reminder.remindAt,
                KEY_RECURRENCE to (reminder.recurrence ?: ""),
            )
            val request = OneTimeWorkRequestBuilder<ReminderWorker>()
                .setInitialDelay(delayMillis, TimeUnit.MILLISECONDS)
                .setInputData(input)
                .addTag(TAG)
                .build()
            WorkManager.getInstance(context.applicationContext)
                .enqueueUniqueWork(
                    "jarvis_reminder_${reminder.id}_${reminder.remindAt}",
                    ExistingWorkPolicy.REPLACE,
                    request,
                )
        }
    }
}
