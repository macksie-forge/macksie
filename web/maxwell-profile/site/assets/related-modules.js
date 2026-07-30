"use strict";

/*
 * Small "elsewhere in the realm" widget for single-module pages: a handful
 * of other modules to wander to next, plus a link back to Manor.
 */

function renderRelatedModules() {
    const container = document.getElementById("related-modules");

    if (!container || typeof MACKSIE_MODULES === "undefined") {
        return;
    }

    container.replaceChildren();

    const activeSlug = document.body.dataset.module || null;

    const manor = document.createElement("a");
    manor.href = "/";
    manor.textContent = "Manor — back to the launcher";
    container.append(manor);

    const others = MACKSIE_MODULES.filter((module) => module.slug !== activeSlug);

    for (let index = others.length - 1; index > 0; index -= 1) {
        const swap = Math.floor(Math.random() * (index + 1));
        [others[index], others[swap]] = [others[swap], others[index]];
    }

    others.slice(0, 4).forEach((module) => {
        const link = document.createElement("a");
        link.href = module.externalHref || `/${module.slug}/`;
        link.textContent = `${module.name} — ${module.tagline}`;
        container.append(link);
    });
}

renderRelatedModules();
