package com.macksie.app.family

import kotlinx.coroutines.delay

/**
 * The sandbox [FamilyRepository]: the family roads walked
 * locally, so the centre face behaves in signed-out previews.
 * "You" are the first linked parent; a second name can stand
 * beside you on a child, and unlinking takes only your own
 * link away.
 */
class FakeFamilyRepository(
    private val selfName: String = "you",
) : FamilyRepository {

    private val children = mutableListOf<FamilyChild>()

    override suspend fun family(): FamilyView {
        delay(SIMULATED_LATENCY_MS)
        return FamilyView(children = children.toList())
    }

    override suspend fun bringIn(childName: String, birthYear: Int, attested: Boolean): FamilyBringIn {
        delay(SIMULATED_LATENCY_MS)
        if (!attested) {
            throw IllegalStateException("The attestation must be spoken: say YES first.")
        }
        val name = childName.trim()
        if (name.isEmpty()) throw IllegalStateException("A name is required.")
        if (children.any { it.name == name }) {
            throw IllegalStateException("That child already stands in your family.")
        }
        children += FamilyChild(
            name = name,
            birthYear = birthYear,
            linkedParents = listOf(selfName),
            shopParent = selfName,
        )
        return FamilyBringIn(
            child = name,
            code = "sandbox-code-for-$name",
            expiresAtMillis = System.currentTimeMillis() + 72L * 60 * 60 * 1000,
        )
    }

    override suspend fun link(childName: String, attested: Boolean): FamilyView {
        delay(SIMULATED_LATENCY_MS)
        if (!attested) {
            throw IllegalStateException("The attestation must be spoken: say YES first.")
        }
        val index = children.indexOfFirst { it.name == childName }
        if (index < 0) throw IllegalStateException("No child by that name stands in your family.")
        val child = children[index]
        if (selfName !in child.linkedParents) {
            children[index] = child.copy(linkedParents = child.linkedParents + selfName)
        }
        return family()
    }

    override suspend fun unlink(childName: String): FamilyView {
        delay(SIMULATED_LATENCY_MS)
        val index = children.indexOfFirst { it.name == childName }
        if (index < 0) throw IllegalStateException("No child by that name stands in your family.")
        val child = children[index]
        children[index] = child.copy(linkedParents = child.linkedParents - selfName)
        return family()
    }

    override suspend fun graduate(childName: String): FamilyView {
        delay(SIMULATED_LATENCY_MS)
        val index = children.indexOfFirst { it.name == childName }
        if (index < 0) throw IllegalStateException("No child by that name stands in your family.")
        children[index] = children[index].copy(graduationStanding = true)
        return family()
    }

    override suspend fun acceptGraduation(): FamilyView {
        delay(SIMULATED_LATENCY_MS)
        return FamilyView(children = children.toList(), myGraduationStanding = false)
    }

    private companion object {
        const val SIMULATED_LATENCY_MS = 350L
    }
}
