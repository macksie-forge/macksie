"use strict";

/*
 * Shared header/footer, injected on every page from one source so the nav
 * never drifts out of sync across 17 Ward pages plus Manor.
 * Requires wards-data.js to be loaded first, and two mount points in the
 * page markup: #site-chrome-top and #site-chrome-footer.
 *
 * Kept deliberately plain (2026-07-30 simplification pass): no marquee
 * ticker, no "best beheld upon thy own machine" warning bar — those read
 * as clutter once there were 18 pages sharing them.
 */

function buildHeader(activeSlug) {
    const bar = document.createElement("header");
    bar.className = "yahoo-bar";

    const logo = document.createElement("a");
    logo.className = "yahoo-logo";
    logo.href = "/";
    logo.textContent = "MACKSIE";

    const nav = document.createElement("nav");
    nav.setAttribute("aria-label", "Ward directory navigation");

    const manorLink = document.createElement("a");
    manorLink.href = "/";
    manorLink.textContent = "Manor";

    if (!activeSlug) {
        manorLink.setAttribute("aria-current", "page");
    }

    nav.append(manorLink);

    MACKSIE_WARDS.forEach((ward) => {
        const link = document.createElement("a");
        link.href = `/${ward.slug}/`;
        link.textContent = ward.name;

        if (ward.slug === activeSlug) {
            link.setAttribute("aria-current", "page");
        }

        nav.append(link);
    });

    const protocolLink = document.createElement("a");
    protocolLink.href = "/maxi/";
    protocolLink.textContent = "Protocol";
    if (activeSlug === "maxi") {
        protocolLink.setAttribute("aria-current", "page");
    }
    nav.append(protocolLink);

    const status = document.createElement("span");
    status.className = "tiny-status";

    const light = document.createElement("span");
    light.className = "status-light";

    status.append(light, document.createTextNode(" ONLINE"));

    bar.append(logo, nav, status);
    return bar;
}

function buildFooter() {
    const footer = document.createElement("footer");
    /* The Keep's footer carries a secret: the year the code came from. */
    footer.dataset.origin = "3002";
    footer.dataset.remember = "the walls remember";

    const line1 = document.createElement("p");
    const strong = document.createElement("strong");
    strong.textContent = "MAXWELL.MACKSIE.COM";
    line1.append(strong, document.createTextNode(" · made by hand, held at home"));

    const line2 = document.createElement("p");
    const updated = document.createElement("span");
    updated.id = "last-updated";
    updated.textContent = "Last updated this very eve";
    line2.append("© Maxwell and Macksie · ", updated);

    /* A hidden span for those who inspect: Dame's signature. */
    const whisper = document.createElement("span");
    whisper.setAttribute("aria-hidden", "true");
    whisper.style.cssText = "font-size:0;line-height:0;color:transparent;";
    whisper.textContent = "The neon hums. The future is never written. — Dame";
    line2.append(whisper);

    footer.append(line1, line2);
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
