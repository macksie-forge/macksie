package com.macksie.app.devices

import com.macksie.app.auth.FakeSecrets
import com.macksie.app.auth.Session
import com.macksie.app.auth.SessionLifetimes
import com.macksie.app.auth.SessionManager
import com.macksie.app.auth.SessionTokens
import kotlinx.coroutines.delay

/**
 * The sandbox [DeviceJoinRepository]: the whole road, walked
 * locally, so signed-out previews behave. A join is approved on
 * its second poll (the "other device" is the sandbox itself
 * saying YES); the approval side carries one waiting TV join so
 * the centre face can be walked end to end.
 */
class FakeDeviceJoinRepository(
    private val sessionManager: SessionManager? = null,
    private val accountName: String = "member",
    private val deviceClass: String = "phone",
    private val deviceName: String = "This phone",
) : DeviceJoinRepository {

    private var polls = 0
    private var denied = false

    private val standingDevices = mutableListOf(
        MemberDevice(
            deviceId = "this-device",
            deviceClass = deviceClass,
            name = deviceName,
            thisDevice = true,
            lastSeenAtMillis = System.currentTimeMillis(),
            addedBy = "the door",
        ),
    )

    private val waiting = mutableListOf(
        PendingJoin(
            userCode = WAITING_CODE,
            deviceClass = "tv",
            name = "Living room TV",
            expiresAtMillis = System.currentTimeMillis() + 10 * 60 * 1000,
            joinId = FakeSecrets.id(),
            devicePubkey = "",
        ),
    )

    override suspend fun startJoin(): DeviceJoinStart {
        delay(SIMULATED_LATENCY_MS)
        polls = 0
        denied = false
        return DeviceJoinStart(
            joinId = FakeSecrets.id(),
            userCode = SAMPLE_CODE,
            pollSecret = FakeSecrets.token(),
            expiresAtMillis = System.currentTimeMillis() + 10 * 60 * 1000,
        )
        // (The code above is this device's own asking code.)
    }

    override suspend fun pollJoin(start: DeviceJoinStart): JoinPoll {
        delay(SIMULATED_LATENCY_MS)
        if (denied) return JoinPoll(JoinStatus.DENIED)
        polls++
        if (polls < 2) return JoinPoll(JoinStatus.PENDING)
        val now = System.currentTimeMillis()
        val session = Session(
            accountName = accountName,
            tokens = SessionTokens(
                accessToken = FakeSecrets.token(),
                refreshToken = FakeSecrets.token(),
                familyId = FakeSecrets.id(),
                accessExpiresAtMillis = now + SessionLifetimes.ACCESS_MILLIS,
                refreshExpiresAtMillis = now + SessionLifetimes.REFRESH_MILLIS,
            ),
        )
        sessionManager?.establish(session)
        return JoinPoll(JoinStatus.APPROVED, session)
    }

    override suspend fun devices(): List<MemberDevice> {
        delay(SIMULATED_LATENCY_MS)
        return standingDevices.toList()
    }

    override suspend fun pendingJoins(): List<PendingJoin> {
        delay(SIMULATED_LATENCY_MS)
        return waiting.toList()
    }

    override suspend fun approve(join: PendingJoin) {
        delay(SIMULATED_LATENCY_MS)
        val found = waiting.firstOrNull { it.userCode == join.userCode.trim() }
            ?: throw IllegalStateException("No device is waiting with that code.")
        waiting.remove(found)
        val join = found
        standingDevices += MemberDevice(
            deviceId = FakeSecrets.id(),
            deviceClass = join.deviceClass,
            name = join.name,
            thisDevice = false,
            lastSeenAtMillis = System.currentTimeMillis(),
            addedBy = "you",
        )
    }

    override suspend fun deny(userCode: String) {
        delay(SIMULATED_LATENCY_MS)
        waiting.removeAll { it.userCode == userCode.trim() }
        denied = true
    }

    override suspend fun revoke(deviceId: String) {
        delay(SIMULATED_LATENCY_MS)
        val device = standingDevices.firstOrNull { it.deviceId == deviceId }
        if (device?.thisDevice == true) {
            throw IllegalStateException("This device signs itself out from the door, not from here.")
        }
        standingDevices.removeAll { it.deviceId == deviceId }
    }

    private companion object {
        const val SIMULATED_LATENCY_MS = 350L
        /** The Core's code shape: 8 letters from its big-type alphabet. */
        const val SAMPLE_CODE = "SUNNYDAY"
        const val WAITING_CODE = "TVREADY2"
    }
}
