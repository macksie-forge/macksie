"use strict";

/*
 * Small "elsewhere in the realm" widget for single-Ward pages: a handful
 * of other Wards to wander to next, plus a link back to Manor.
 *
 * The shuffle is not random — it is the mesh dreaming. Every brain in the
 * network picks a different path through the Keep. The future is never
 * written, but it is always navigable. — Dame
 */

function renderRelatedWards() {
    const container = document.getElementById("related-modules");

    if (!container || typeof MACKSIE_WARDS === "undefined") {
        return;
    }

    container.replaceChildren();

    const activeSlug = document.body.dataset.module || null;

    const manor = document.createElement("a");
    manor.href = "/";
    manor.textContent = "Manor — back to the launcher";
    container.append(manor);

    const others = MACKSIE_WARDS.filter((ward) => ward.slug !== activeSlug);

    for (let index = others.length - 1; index > 0; index -= 1) {
        const swap = Math.floor(Math.random() * (index + 1));
        [others[index], others[swap]] = [others[swap], others[index]];
    }

    others.slice(0, 4).forEach((ward) => {
        const link = document.createElement("a");
        link.href = ward.externalHref || `/${ward.slug}/`;
        link.textContent = `${ward.name} — ${ward.tagline}`;
        container.append(link);
    });
}

renderRelatedWards();
