package com.macksie.app.game

import android.annotation.SuppressLint
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Looper
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * The Field's own eyes while its room stands: a location watch
 * over the platform's LocationManager (the house's pattern —
 * LocationSharingService and NavGuidanceService keep the same
 * watch for their own work) and the phone's heading from its
 * rotation sensor. Both flows are quiet when nothing stands:
 * the room starts the watch when it opens and stops it when it
 * closes, and nothing here publishes anywhere — the room
 * decides what a fix is for (a dwell, a plant, a rendezvous
 * step), act by act.
 */
class FieldFixSource(private val context: Context) {

    private val _fix = MutableStateFlow<GameFix?>(null)
    val fix: StateFlow<GameFix?> = _fix

    private val _heading = MutableStateFlow<Float?>(null)
    val heading: StateFlow<Float?> = _heading

    private var locationManager: LocationManager? = null
    private var sensorManager: SensorManager? = null

    private val locationListener = object : LocationListener {
        override fun onLocationChanged(location: Location) {
            _fix.value = GameFix(
                lat = location.latitude,
                lon = location.longitude,
                accuracyM = if (location.hasAccuracy()) location.accuracy.toDouble() else 65_000.0,
                atSeconds = (location.time / 1000L).coerceAtLeast(0L),
            )
        }

        override fun onProviderEnabled(provider: String) {}
        override fun onProviderDisabled(provider: String) {}
    }

    private val sensorListener = object : SensorEventListener {
        private val rotation = FloatArray(9)
        private val orientation = FloatArray(3)

        override fun onSensorChanged(event: SensorEvent) {
            if (event.sensor.type != Sensor.TYPE_ROTATION_VECTOR) return
            SensorManager.getRotationMatrixFromVector(rotation, event.values)
            SensorManager.getOrientation(rotation, orientation)
            val azimuth = (Math.toDegrees(orientation[0].toDouble()) + 360.0) % 360.0
            _heading.value = azimuth.toFloat()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
    }

    @SuppressLint("MissingPermission")
    fun start() {
        if (locationManager == null) {
            val manager = context.getSystemService(LocationManager::class.java)
            locationManager = manager
            for (provider in listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)) {
                runCatching {
                    manager.requestLocationUpdates(provider, 2_000L, 2f, locationListener, Looper.getMainLooper())
                    manager.getLastKnownLocation(provider)?.let { locationListener.onLocationChanged(it) }
                }
            }
        }
        if (sensorManager == null) {
            val sensors = context.getSystemService(SensorManager::class.java)
            sensorManager = sensors
            sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)?.let { sensor ->
                sensors.registerListener(sensorListener, sensor, SensorManager.SENSOR_DELAY_UI)
            }
        }
    }

    fun stop() {
        locationManager?.removeUpdates(locationListener)
        locationManager = null
        sensorManager?.unregisterListener(sensorListener)
        sensorManager = null
    }
}
