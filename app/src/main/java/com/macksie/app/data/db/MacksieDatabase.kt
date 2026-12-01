package com.macksie.app.data.db

import androidx.room.Database
import androidx.room.RoomDatabase

@Database(
    entities = [ContactEntity::class, MessageEntity::class],
    version = 3,
    exportSchema = true,
)
abstract class MacksieDatabase : RoomDatabase() {
    abstract fun contactDao(): ContactDao
    abstract fun messageDao(): MessageDao

    companion object {
        const val FILE_NAME = "macksie.db"
    }
}
