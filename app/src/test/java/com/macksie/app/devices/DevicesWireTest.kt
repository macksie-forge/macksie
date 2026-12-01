package com.macksie.app.devices

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The device-join wire contract (completion item (g)): the
 * shapes the door and the centre parse, in the expected Core
 * shapes. The coordinator's wire proof walks the same shapes
 * against the built Core; a divergence found there rewrites
 * these fixtures — servers win.
 */
class DevicesWireTest {

    @Test
    fun startParsesTheDoorsAnswer() {
        val start = DevicesWire.parseStart(
            JSONObject(
                """{"join_id":"j1","user_code":"246810","poll_secret":"s3cret",
                    "expires_at":1796000000}""",
            ),
        )
        assertEquals("j1", start.joinId)
        assertEquals("246810", start.userCode)
        assertEquals("s3cret", start.pollSecret)
        // Seconds on the wire become millis on the phone.
        assertEquals(1_796_000_000_000L, start.expiresAtMillis)
    }

    @Test
    fun startPrefersMillisWhenBothStand() {
        val start = DevicesWire.parseStart(
            JSONObject(
                """{"join_id":"j1","user_code":"246810","poll_secret":"s",
                    "expires_at_ms":1796000000000,"expires_at":1796000000}""",
            ),
        )
        assertEquals(1_796_000_000_000L, start.expiresAtMillis)
    }

    @Test
    fun pollApprovedReadsTheCoresFlatOutcome() {
        // The Core's PollOutcome is flat: account + token fields
        // at the top level, the family named session_family_id.
        val poll = DevicesWire.parsePoll(
            JSONObject(
                """{"status":"approved","account":"knight","device_id":"dev-abc",
                    "access_token":"a","refresh_token":"r",
                    "session_family_id":"f1","access_expires_at_ms":1000,
                    "refresh_expires_at_ms":2000}""",
            ),
        )
        assertEquals(JoinStatus.APPROVED, poll.status)
        assertEquals("knight", poll.session?.accountName)
        assertEquals("f1", poll.session?.tokens?.familyId)
    }

    @Test
    fun grantBytesAreTheCoresCanonicalBytes() {
        val bytes = DevicesWire.grantSignedBytes("join-1", "PUBKEY", "SUNNYDAY")
        assertEquals(
            "macksie-device-join-v1\njoin-1\nPUBKEY\nSUNNYDAY",
            bytes.toString(Charsets.UTF_8),
        )
    }

    @Test
    fun pollPendingCarriesNoSession() {
        val poll = DevicesWire.parsePoll(JSONObject("""{"status":"pending"}"""))
        assertEquals(JoinStatus.PENDING, poll.status)
        assertNull(poll.session)
    }

    @Test
    fun pollApprovedCarriesTheFirstSession() {
        val poll = DevicesWire.parsePoll(
            JSONObject(
                """{"status":"approved","session":{
                    "account_name":"knight","access_token":"a","refresh_token":"r",
                    "family_id":"f1","access_expires_at_ms":1000,
                    "refresh_expires_at_ms":2000}}""",
            ),
        )
        assertEquals(JoinStatus.APPROVED, poll.status)
        assertEquals("knight", poll.session?.accountName)
        assertEquals("f1", poll.session?.tokens?.familyId)
    }

    @Test
    fun pollDeniedAndExpiredSpeakPlainly() {
        assertEquals(
            JoinStatus.DENIED,
            DevicesWire.parsePoll(JSONObject("""{"status":"denied"}""")).status,
        )
        assertEquals(
            JoinStatus.EXPIRED,
            DevicesWire.parsePoll(JSONObject("""{"status":"expired"}""")).status,
        )
    }

    @Test
    fun devicesParseWithThisDeviceMarked() {
        val devices = DevicesWire.parseDevices(
            JSONObject(
                """{"devices":[
                   {"device_id":"d1","class":"phone","name":"Pixel",
                    "this_device":true,"last_seen_at":1796000000,
                    "added_by":"the door"},
                   {"device_id":"d2","class":"tv","name":"Living room TV",
                    "last_seen_at_ms":1796000000000,"added_by":"knight"}]}""",
            ),
        )
        assertEquals(2, devices.size)
        assertTrue(devices[0].thisDevice)
        assertEquals(1_796_000_000_000L, devices[0].lastSeenAtMillis)
        assertFalse(devices[1].thisDevice)
        assertEquals("tv", devices[1].deviceClass)
        assertEquals("knight", devices[1].addedBy)
    }

    @Test
    fun pendingParsesWaitingJoins() {
        val pending = DevicesWire.parsePending(
            JSONObject(
                """{"pending":[
                   {"join_id":"j7","user_code":"TVREADY2","device_pubkey":"PUBKEY",
                    "class":"tv","name":"Kitchen TV",
                    "expires_at":1796000000}]}""",
            ),
        )
        assertEquals(1, pending.size)
        assertEquals("TVREADY2", pending[0].userCode)
        assertEquals("tv", pending[0].deviceClass)
        // The grant is signed over the join id + the new key.
        assertEquals("j7", pending[0].joinId)
        assertEquals("PUBKEY", pending[0].devicePubkey)
        assertEquals(1_796_000_000_000L, pending[0].expiresAtMillis)
    }

    @Test
    fun parsersShrugAtMissingFields() {
        assertTrue(DevicesWire.parseDevices(JSONObject("{}")).isEmpty())
        assertTrue(DevicesWire.parsePending(JSONObject("{}")).isEmpty())
        val device = DevicesWire.parseDevice(JSONObject("""{"device_id":"d9"}"""))
        assertEquals("phone", device.deviceClass)
        assertNull(device.lastSeenAtMillis)
        assertNull(device.addedBy)
    }

    @Test
    fun classSignsStandForTheirKinds() {
        assertEquals("▭", deviceClassSign("tv"))
        assertEquals("▯", deviceClassSign("phone"))
        assertEquals("▣", deviceClassSign("desktop"))
    }
}
