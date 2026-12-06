package com.macksie.app.ui

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The Split's app face, pinned at the source (2026-11-30), in
 * the DesignPassContractTest style: the Split read lives in the
 * session-carrying split repository (the Core resolves
 * /api/v1/split against the member's Bearer token — the porch's
 * anonymous entrance client never attaches a session and no
 * longer reads this road), the model parses the Core's REAL
 * member_view shape (rule.eras with *_pct percents, below_usd
 * dollars, commons.target_usd, mine.total_usd, mine.status,
 * totals.days_divided), the Bank room's panel speaks the
 * boundary in the response's own words, and no word in the
 * panel promises a payment — the machinery computes and shows;
 * it does not pay, and the face must never say otherwise.
 */
class SplitContractTest {

    private fun uiRoot(): File {
        var dir: File? = File(System.getProperty("user.dir"))
        repeat(5) {
            val candidate = File(dir, "src/main/java/com/macksie/app/ui")
            if (candidate.isDirectory) return candidate
            dir = dir?.parentFile
        }
        error("the ui source tree was not found from ${System.getProperty("user.dir")}")
    }

    private fun read(relative: String): String =
        File(uiRoot(), relative).readText()

    private fun porchRepository(): String =
        File(uiRoot(), "../porch/EntranceRepository.kt").readText()

    private fun splitModels(): String =
        File(uiRoot(), "../split/SplitModels.kt").readText()

    private fun splitHttpRepository(): String =
        File(uiRoot(), "../split/HttpSplitRepository.kt").readText()

    private fun splitFakeRepository(): String =
        File(uiRoot(), "../split/FakeSplitRepository.kt").readText()

    /** The Split panel's own source: from its section marker to
     *  the sockets that follow it in PublicRoomsScreen.kt. */
    private fun splitPanel(): String {
        val rooms = read("openworld/PublicRoomsScreen.kt")
        val start = rooms.indexOf("The Split ------------------------------")
        val end = rooms.indexOf("The 33 sockets of the Bank stone")
        assertTrue("the Split panel stands in the Bank room", start >= 0 && end > start)
        return rooms.substring(start, end)
    }

    @Test
    fun theSessionRepositoryReadsTheSplitRoad() {
        val repo = splitHttpRepository()
        assertTrue(repo.contains("class HttpSplitRepository("))
        assertTrue(repo.contains("suspend fun split(): SplitView"))
        assertTrue(repo.contains("""request("GET", "/api/v1/split", null)"""))
        assertTrue(splitModels().contains("data class SplitView("))
    }

    @Test
    fun theSessionRepositoryAttachesTheMembersBearerToken() {
        val repo = splitHttpRepository()
        assertTrue(repo.contains("private val sessionManager: SessionManager"))
        assertTrue(repo.contains("private val baseUrl: String"))
        assertTrue(repo.contains("sessionManager.current()"))
        assertTrue(repo.contains("\"Bearer ${'$'}{session.tokens.accessToken}\""))
        assertTrue(repo.contains("No session."))
    }

    @Test
    fun thePorchRepositoryNoLongerReadsTheSplitRoad() {
        val porch = porchRepository()
        assertFalse(porch.contains("/api/v1/split"))
        assertFalse(porch.contains("suspend fun split()"))
        assertFalse(porch.contains("data class SplitView"))
    }

    @Test
    fun theAppWiresTheSplitRepositoryBesideBenevolenceOnTheCoreBase() {
        val app = File(uiRoot(), "../MacksieApp.kt").readText()
        assertTrue(app.contains("lateinit var splitRepository: com.macksie.app.split.SplitRepository"))
        assertTrue(app.contains("com.macksie.app.split.HttpSplitRepository("))
        assertTrue(app.contains("BuildConfig.MACKSIE_API_BASE_URL"))
        val rooms = read("openworld/PublicRoomsScreen.kt")
        assertTrue(rooms.contains("splitRepository: SplitRepository? = null"))
        assertTrue(rooms.contains("BankRoom(repository, splitRepository, bankRepository)"))
        assertTrue(rooms.contains("splitRepository ?: throw"))
    }

    @Test
    fun theParserCarriesTheBoundaryAndRealWireFieldsWhole() {
        val models = splitModels()
        assertTrue(models.contains("""settlement.optString("words")"""))
        assertTrue(models.contains("""era.optDouble("founder_pct")"""))
        assertTrue(models.contains("""era.optDouble("commons_pct")"""))
        assertTrue(models.contains("""era.optDouble("members_pct")"""))
        assertTrue(models.contains("""era.nullDouble("below_usd")"""))
        assertTrue(models.contains("""rule.optString("era_now")"""))
        assertTrue(models.contains("""totals.optInt("days_divided")"""))
        assertTrue(models.contains("""commons.optDouble("target_usd")"""))
        assertTrue(models.contains("""commons.nullDouble("reserve_usd")"""))
        assertTrue(models.contains("""mine.optLong("citizenship_sats")"""))
        assertTrue(models.contains("""mine.optLong("standing_sats")"""))
        assertTrue(models.contains("""mine.nullDouble("total_usd")"""))
        assertTrue(models.contains("""mine.optString("status")"""))
    }

    @Test
    fun theImaginedWireFieldsAreGone() {
        val all = splitModels() + splitHttpRepository() + splitPanel() + porchRepository()
        for (field in listOf(
            "founder_bps", "founderBps", "until_usd_cents", "inflow_usd_cents",
            "target_usd_cents", "monthly_costs_usd_cents", "usd_cents",
            "mine.dust", "SplitDust", "kid_weight_ridden", "days_present",
        )) {
            assertFalse("the imagined field must not stand: $field", all.contains(field))
        }
    }

    @Test
    fun theFakeStandsHonestAndUndivided() {
        val fake = splitFakeRepository()
        assertTrue(fake.contains("daysDivided = 0"))
        assertTrue(fake.contains("\"counsel_pending\""))
        assertTrue(fake.contains("status = \"waiting\""))
        assertTrue(fake.contains("totalUsd = null"))
    }

    @Test
    fun thePanelExplainsItselfInOnePlainSentenceFirst() {
        val panel = splitPanel()
        assertTrue(
            panel.contains(
                "The kingdom's gift pot is divided on paper by a public rule — counted, never hidden.",
            ),
        )
    }

    @Test
    fun thePanelRendersTheBoundaryWordsFromTheResponse() {
        val panel = splitPanel()
        assertTrue(panel.contains("view.settlement.words"))
        assertFalse(panel.contains("settlement waits for it. Nothing here is a payment"))
    }

    @Test
    fun theThreePercentagesComeFromTheEraPctFields() {
        val panel = splitPanel()
        assertTrue(panel.contains("era.founderPct"))
        assertTrue(panel.contains("era.commonsPct"))
        assertTrue(panel.contains("era.membersPct"))
        assertTrue(panel.contains("of every 100"))
        assertTrue(panel.contains("doorShare(era.founderPct)"))
    }

    @Test
    fun thePanelShowsTheCommonsReserveAgainstItsTarget() {
        val panel = splitPanel()
        assertTrue(panel.contains("Commons reserve:"))
        assertTrue(panel.contains("view.commons.reserveSats"))
        assertTrue(panel.contains("view.commons.targetUsd"))
    }

    @Test
    fun thePanelShowsMyCountedShareAndTheDustStanding() {
        val panel = splitPanel()
        assertTrue(panel.contains("Citizenship:"))
        assertTrue(panel.contains("view.mine.citizenshipSats"))
        assertTrue(panel.contains("Standing:"))
        assertTrue(panel.contains("view.mine.standingSats"))
        assertTrue(panel.contains("Total counted:"))
        assertTrue(panel.contains("view.mine.totalSats"))
        assertTrue(panel.contains("view.mine.totalUsd"))
        assertTrue(panel.contains("dustWords(view.mine.status)"))
        assertTrue(panel.contains("counting threshold"))
    }

    @Test
    fun anUndividedPotSpeaksItsHonestEmptyWords() {
        val panel = splitPanel()
        assertTrue(panel.contains("view.daysDivided == 0"))
        assertTrue(panel.contains("No gift days counted yet."))
    }

    @Test
    fun noWordInThePanelPromisesPayment() {
        val panel = splitPanel().lowercase()
        for (word in listOf("withdraw", "cash out", "cashout", "payout", "pay out", "spendable", "you are owed", "claim your")) {
            assertFalse("the Split panel must never say: $word", panel.contains(word))
        }
    }
}
