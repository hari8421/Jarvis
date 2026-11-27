package com.jarvis.companion.notifications

import android.content.Context
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import androidx.work.CoroutineWorker
import com.jarvis.companion.JarvisApp
import com.jarvis.companion.data.JarvisDatabase
import com.jarvis.companion.data.ReminderEntity
import java.util.concurrent.TimeUnit

class ReminderWorker(
    context: Context,
    params: WorkerParameters,
) : CoroutineWorker(context, params) {

    override suspend fun doWork(): Result {
        val id = inputData.getString(KEY_ID) ?: return Result.failure()
        val title = inputData.getString(KEY_TITLE) ?: "Jarvis reminder"
        val body = inputData.getString(KEY_BODY) ?: "You have a reminder due."
        val enabled = (applicationContext as? JarvisApp)
            ?.settingsStore?.settings?.value?.notificationsEnabled ?: true
        if (enabled) Notifications.show(applicationContext, id.hashCode(), title, body)
        JarvisDatabase.get(applicationContext).reminderDao().markDelivered(id)
        return Result.success()
    }

    companion object {
        const val KEY_ID = "reminder_id"
        const val KEY_TITLE = "reminder_title"
        const val KEY_BODY = "reminder_body"
        const val TAG = "jarvis_reminder"

        fun enqueue(context: Context, reminder: ReminderEntity, delayMillis: Long) {
            val input = workDataOf(
                KEY_ID to reminder.id,
                KEY_TITLE to reminder.title,
                KEY_BODY to "Reminder due at ${reminder.remindAt}",
            )
            val request = OneTimeWorkRequestBuilder<ReminderWorker>()
                .setInitialDelay(delayMillis, TimeUnit.MILLISECONDS)
                .setInputData(input)
                .addTag(TAG)
                .build()
            WorkManager.getInstance(context.applicationContext)
                .enqueueUniqueWork("jarvis_reminder_${reminder.id}", ExistingWorkPolicy.REPLACE, request)
        }
    }
}
