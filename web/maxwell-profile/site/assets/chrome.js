"use strict";

/*
 * Shared header/ticker/footer, injected on every page from one source so
 * the nav never drifts out of sync across 17 module pages plus Manor.
 * Requires modules-data.js to be loaded first, and two mount points in the
 * page markup: #site-chrome-top and #site-chrome-footer.
 */

function buildHeader(activeSlug) {
    const wrapper = document.createDocumentFragment();

    const warning = document.createElement("div");
    warning.className = "browser-warning";

    const warnLeft = document.createElement("span");
    warnLeft.textContent = "★ BEST BEHELD UPON THY OWN MACHINE ★";

    const warnRight = document.createElement("span");
    warnRight.textContent = "NO SPIES · NO WORDPRESS · NO CORPORATE LANDLORD";

    warning.append(warnLeft, warnRight);

    const bar = document.createElement("header");
    bar.className = "yahoo-bar";

    const logo = document.createElement("a");
    logo.className = "yahoo-logo";
    logo.href = "/";
    logo.textContent = "MACKSIE!";

    const nav = document.createElement("nav");
    nav.setAttribute("aria-label", "Module directory navigation");

    const manorLink = document.createElement("a");
    manorLink.href = "/";
    manorLink.textContent = "Manor";

    if (!activeSlug) {
        manorLink.setAttribute("aria-current", "page");
    }

    nav.append(manorLink);

    MACKSIE_MODULES.forEach((module) => {
        const link = document.createElement("a");
        link.href = `/${module.slug}/`;
        link.textContent = module.name;

        if (module.slug === activeSlug) {
            link.setAttribute("aria-current", "page");
        }

        nav.append(link);
    });

    const status = document.createElement("span");
    status.className = "tiny-status";

    const light = document.createElement("span");
    light.className = "status-light";

    status.append(light, document.createTextNode(" KEEP OF MY LORD"));

    bar.append(logo, nav, status);

    const ticker = document.createElement("div");
    ticker.className = "ticker";
    ticker.setAttribute("aria-label", "Macksie announcement");

    const tickerTrack = document.createElement("div");
    tickerTrack.className = "ticker-track";
    tickerTrack.textContent =
        "HEAR YE, HEAR YE — WELCOME TO MY LORD MAXWELL'S MACKSIE ★ CEASE THY " +
        "RENTING OF THY DIGITAL LIFE ★ THE PERSONAL INTERNET RETURNS ★ OPEN " +
        "SOURCE ★ SELF HOSTED ★ CREATOR OWNED ★ LIGHTNING POWERED ★";

    ticker.append(tickerTrack);

    wrapper.append(warning, bar, ticker);
    return wrapper;
}

function buildFooter() {
    const footer = document.createElement("footer");

    const line1 = document.createElement("p");
    const strong = document.createElement("strong");
    strong.textContent = "MAXWELL.MACKSIE.COM";
    line1.append(strong, document.createTextNode(" · MADE BY HAND · HELD AT HOME · NO WORDPRESS"));

    const line2 = document.createElement("p");
    const updated = document.createElement("span");
    updated.id = "last-updated";
    updated.textContent = "Last updated this very eve";
    line2.append("© My Lord Maxwell and Macksie · ", updated);

    const buttons = document.createElement("div");
    buttons.className = "footer-buttons";

    ["OPEN SOURCE", "SELF HOSTED", "LIGHTNING READY", "MADE BY HUMAN HANDS"].forEach((label) => {
        const span = document.createElement("span");
        span.textContent = label;
        buttons.append(span);
    });

    footer.append(line1, line2, buttons);
    return footer;
}

function mountChrome() {
    const top = document.getElementById("site-chrome-top");
    const bottom = document.getElementById("site-chrome-footer");
    const activeSlug = document.body.dataset.module || null;

    if (top) {
        top.replaceWith(buildHeader(activeSlug));
    }

    if (bottom) {
        bottom.replaceWith(buildFooter());
    }

    const updated = document.getElementById("last-updated");

    if (updated) {
        const modified = new Date(document.lastModified);
        updated.textContent = `Last updated ${modified.toLocaleDateString()}`;
    }
}

mountChrome();
