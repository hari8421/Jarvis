package com.jarvis.companion.notifications

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.jarvis.companion.data.JarvisDatabase
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.time.Duration
import java.time.Instant

/** Re-arms undelivered reminders after boot or an app update. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val action = intent.action
        if (action != Intent.ACTION_BOOT_COMPLETED &&
            action != Intent.ACTION_LOCKED_BOOT_COMPLETED &&
            action != Intent.ACTION_MY_PACKAGE_REPLACED
        ) {
            return
        }

        val pending = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                val now = Instant.now()
                val dao = JarvisDatabase.get(context.applicationContext).reminderDao()
                dao.pending().forEach { reminder ->
                    val remindAt = runCatching { Instant.parse(reminder.remindAt) }.getOrNull()
                        ?: return@forEach
                    val delay = maxOf(0L, Duration.between(now, remindAt).toMillis())
                    ReminderWorker.enqueue(context.applicationContext, reminder, delay)
                }
            } catch (e: Exception) {
                // Best effort: WorkManager's own persistence covers most reboots.
            } finally {
                pending.finish()
            }
        }
    }
}
