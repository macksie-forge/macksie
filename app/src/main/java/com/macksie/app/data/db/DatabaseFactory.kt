package com.macksie.app.data.db

import android.content.Context
import androidx.room.Room
import androidx.room.migration.Migration
import androidx.sqlite.SQLiteConnection
import androidx.sqlite.execSQL
import kotlinx.coroutines.Dispatchers
import net.zetetic.database.sqlcipher.driver.SQLCipherDriver

/**
 * Builds the encrypted Room database.
 *
 * Uses the maintained `net.zetetic:sqlcipher-android` 4.x artifact with its
 * Room driver ([SQLCipherDriver], added in 4.18) — NOT the deprecated
 * `android-database-sqlcipher`, and NOT the 5.0 beta line, which is not
 * compatible with 4.x databases by default (brief §1.5).
 */
object DatabaseFactory {

    fun create(context: Context): MacksieDatabase {
        val key = DbKeyProvider(context.applicationContext).key()
        val driver = SQLCipherDriver(key, null, null)
        return Room.databaseBuilder(
            context.applicationContext,
            MacksieDatabase::class.java,
            MacksieDatabase.FILE_NAME,
        )
            .setDriver(driver)
            .addMigrations(MIGRATION_1_2, MIGRATION_2_3, MIGRATION_3_4)
            .setQueryCoroutineContext(Dispatchers.IO)
            .build()
    }

    /**
     * v2: messages gain the voice-note columns (the recording's
     * Core id, its shape and size, and where it rests on this
     * phone). All nullable — every word spoken before voice
     * notes arrived simply has none.
     */
    /**
     * v3: messages gain their kind (text | voice | system |
     * proposal) and, for a proposal, its Core id and stone
     * (item (c)). Old words read as plain text.
     */
    private val MIGRATION_2_3 = object : Migration(2, 3) {
        override fun migrate(connection: SQLiteConnection) {
            connection.execSQL("ALTER TABLE messages ADD COLUMN kind TEXT NOT NULL DEFAULT 'text'")
            connection.execSQL("ALTER TABLE messages ADD COLUMN proposalId TEXT")
            connection.execSQL("ALTER TABLE messages ADD COLUMN proposalStone TEXT")
        }
    }

    /**
     * v4: messages gain their vanishing fuse (EXPANSION.md §1) —
     * the seconds the sender chose and the moment the message
     * goes. Both nullable: every word spoken before vanishing
     * arrived simply stays.
     */
    private val MIGRATION_3_4 = object : Migration(3, 4) {
        override fun migrate(connection: SQLiteConnection) {
            connection.execSQL("ALTER TABLE messages ADD COLUMN vanishAfterSeconds INTEGER")
            connection.execSQL("ALTER TABLE messages ADD COLUMN vanishesAtMillis INTEGER")
        }
    }

    private val MIGRATION_1_2 = object : Migration(1, 2) {
        override fun migrate(connection: SQLiteConnection) {
            connection.execSQL("ALTER TABLE messages ADD COLUMN mediaId TEXT")
            connection.execSQL("ALTER TABLE messages ADD COLUMN mediaMime TEXT")
            connection.execSQL("ALTER TABLE messages ADD COLUMN mediaSizeBytes INTEGER")
            connection.execSQL("ALTER TABLE messages ADD COLUMN mediaLocalPath TEXT")
        }
    }
}
