package com.macksie.home

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import java.nio.charset.StandardCharsets

/**
 * A Macksie phone found on the local network via mDNS/DNS-SD, with no
 * internet or external server involved — just this device and the peer on
 * the same Wi-Fi/hotspot.
 */
data class NearbyPeer(
    val identity: String,
    val host: String,
    val port: Int,
)

/**
 * Advertises this device on the local network and discovers other Macksie
 * devices doing the same, using Android's built-in NsdManager (a wrapper
 * around mDNS/DNS-SD). This works with no internet connection at all — only
 * a shared Wi-Fi network or hotspot between the two devices.
 *
 * Advertising currently announces this *device*, not a running Core — once
 * a Core is embedded in the app, the advertised port becomes that Core's
 * real LAN port instead of a placeholder.
 */
class NearbyDiscovery(context: Context) {
    private val nsdManager =
        context.applicationContext
            .getSystemService(Context.NSD_SERVICE) as NsdManager

    private var registrationListener: NsdManager.RegistrationListener? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null

    fun startAdvertising(identity: String, port: Int) {
        stopAdvertising()

        val serviceInfo = NsdServiceInfo().apply {
            serviceName = identity.ifBlank { "macksie-device" }
            serviceType = SERVICE_TYPE
            setPort(port)
            setAttribute("identity", identity)
        }

        val listener = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(info: NsdServiceInfo) = Unit

            override fun onRegistrationFailed(
                info: NsdServiceInfo,
                errorCode: Int,
            ) {
                registrationListener = null
            }

            override fun onServiceUnregistered(info: NsdServiceInfo) = Unit

            override fun onUnregistrationFailed(
                info: NsdServiceInfo,
                errorCode: Int,
            ) = Unit
        }

        registrationListener = listener
        nsdManager.registerService(
            serviceInfo,
            NsdManager.PROTOCOL_DNS_SD,
            listener,
        )
    }

    fun stopAdvertising() {
        registrationListener?.let { listener ->
            runCatching { nsdManager.unregisterService(listener) }
        }
        registrationListener = null
    }

    fun startDiscovery(
        onPeerFound: (NearbyPeer) -> Unit,
        onPeerLost: (String) -> Unit,
    ) {
        stopDiscovery()

        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit

            override fun onStartDiscoveryFailed(
                serviceType: String,
                errorCode: Int,
            ) {
                discoveryListener = null
            }

            override fun onStopDiscoveryFailed(
                serviceType: String,
                errorCode: Int,
            ) = Unit

            override fun onDiscoveryStopped(serviceType: String) = Unit

            override fun onServiceFound(service: NsdServiceInfo) {
                if (!service.serviceType.startsWith(SERVICE_TYPE_PREFIX)) {
                    return
                }

                nsdManager.resolveService(
                    service,
                    object : NsdManager.ResolveListener {
                        override fun onResolveFailed(
                            info: NsdServiceInfo,
                            errorCode: Int,
                        ) = Unit

                        override fun onServiceResolved(info: NsdServiceInfo) {
                            val host = info.host?.hostAddress ?: return

                            val identity = info.attributes["identity"]
                                ?.let { bytes ->
                                    String(bytes, StandardCharsets.UTF_8)
                                }
                                ?: info.serviceName

                            onPeerFound(
                                NearbyPeer(
                                    identity = identity,
                                    host = host,
                                    port = info.port,
                                ),
                            )
                        }
                    },
                )
            }

            override fun onServiceLost(service: NsdServiceInfo) {
                onPeerLost(service.serviceName)
            }
        }

        discoveryListener = listener
        nsdManager.discoverServices(
            SERVICE_TYPE,
            NsdManager.PROTOCOL_DNS_SD,
            listener,
        )
    }

    fun stopDiscovery() {
        discoveryListener?.let { listener ->
            runCatching { nsdManager.stopServiceDiscovery(listener) }
        }
        discoveryListener = null
    }

    private companion object {
        const val SERVICE_TYPE = "_macksie._tcp."
        const val SERVICE_TYPE_PREFIX = "_macksie._tcp"
    }
}
