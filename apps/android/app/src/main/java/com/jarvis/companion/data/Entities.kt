package com.jarvis.companion.data

import androidx.room.ColumnInfo
import androidx.room.Dao
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.Upsert
import com.jarvis.companion.api.Reminder
import com.jarvis.companion.api.Task
import kotlinx.coroutines.flow.Flow

@Entity(tableName = "tasks")
data class TaskEntity(
    @PrimaryKey val id: String,
    val title: String,
    val notes: String? = null,
    @ColumnInfo(name = "due_at") val dueAt: String? = null,
    val recurrence: String? = null,
    val completed: Boolean = false,
    @ColumnInfo(name = "created_at") val createdAt: String,
    val execute: Boolean = false,
    @ColumnInfo(name = "last_run_at") val lastRunAt: String? = null,
    @ColumnInfo(name = "last_output") val lastOutput: String? = null,
    @ColumnInfo(name = "last_error") val lastError: String? = null,
)

@Entity(tableName = "reminders")
data class ReminderEntity(
    @PrimaryKey val id: String,
    @ColumnInfo(name = "task_id") val taskId: String? = null,
    val title: String,
    @ColumnInfo(name = "remind_at") val remindAt: String,
    val recurrence: String? = null,
    val delivered: Boolean = false,
)

@Dao
interface TaskDao {
    @Query("SELECT * FROM tasks ORDER BY completed ASC, due_at IS NULL ASC, due_at ASC, created_at DESC")
    fun observeTasks(): Flow<List<TaskEntity>>

    @Upsert
    suspend fun upsertAll(tasks: List<TaskEntity>)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insert(task: TaskEntity)

    @Query("UPDATE tasks SET completed = 1 WHERE id = :id")
    suspend fun markComplete(id: String)

    @Query("DELETE FROM tasks")
    suspend fun clear()
}

@Dao
interface ReminderDao {
    @Query("SELECT * FROM reminders ORDER BY remind_at ASC")
    fun observeReminders(): Flow<List<ReminderEntity>>

    @Query("SELECT * FROM reminders WHERE delivered = 0 ORDER BY remind_at ASC")
    suspend fun pending(): List<ReminderEntity>

    @Upsert
    suspend fun upsertAll(reminders: List<ReminderEntity>)

    @Query("UPDATE reminders SET delivered = 1 WHERE id = :id")
    suspend fun markDelivered(id: String)

    @Query("DELETE FROM reminders")
    suspend fun clear()
}

fun Task.toEntity(): TaskEntity = TaskEntity(
    id = id,
    title = title,
    notes = notes,
    dueAt = dueAt,
    recurrence = recurrence,
    completed = completed,
    createdAt = createdAt,
    execute = execute,
    lastRunAt = lastRunAt,
    lastOutput = lastOutput,
    lastError = lastError,
)

fun TaskEntity.toDto(): Task = Task(
    id = id,
    title = title,
    notes = notes,
    dueAt = dueAt,
    recurrence = recurrence,
    completed = completed,
    createdAt = createdAt,
    execute = execute,
    lastRunAt = lastRunAt,
    lastOutput = lastOutput,
    lastError = lastError,
)

fun Reminder.toEntity(): ReminderEntity = ReminderEntity(
    id = id,
    taskId = taskId,
    title = title,
    remindAt = remindAt,
    recurrence = recurrence,
    delivered = delivered,
)

fun ReminderEntity.toDto(): Reminder = Reminder(
    id = id,
    taskId = taskId,
    title = title,
    remindAt = remindAt,
    recurrence = recurrence,
    delivered = delivered,
)
