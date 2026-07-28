"use strict";

const fallbackModules = [
    { name: "Com", description: "Private communication.", status: "BUILDING" },
    { name: "Files", description: "Your cloud.", status: "PLANNED" },
    { name: "Music", description: "Creator-owned music.", status: "PLANNED" },
    { name: "Video", description: "Creator-owned video.", status: "PLANNED" },
    { name: "Arcade", description: "Games and netplay.", status: "PLANNED" },
    { name: "Software", description: "Open software.", status: "PLANNED" },
    { name: "Pay", description: "Lightning payments.", status: "PLANNED" },
    { name: "Relay", description: "Emergency communication.", status: "FUTURE" }
];

function setText(id, value) {
    const element = document.getElementById(id);

    if (element && value) {
        element.textContent = value;
    }
}

function renderModules(modules) {
    const directory = document.getElementById("module-directory");
    const topEight = document.getElementById("top-eight-grid");

    if (!directory || !topEight) {
        return;
    }

    directory.replaceChildren();
    topEight.replaceChildren();

    modules.slice(0, 8).forEach((module) => {
        const entry = document.createElement("div");
        entry.className = "directory-item";

        const link = document.createElement("a");
        link.href = "#";
        link.textContent = module.name;

        const description = document.createElement("p");
        description.textContent = module.description;

        const status = document.createElement("span");
        status.textContent = module.status;

        entry.append(link, description, status);
        directory.append(entry);

        const topItem = document.createElement("div");
        topItem.className = "top-eight-item";
        topItem.textContent = module.name;
        topEight.append(topItem);
    });
}

async function loadProfile() {
    try {
        const response = await fetch("/profile.json", {
            cache: "no-store"
        });

        if (!response.ok) {
            throw new Error(`Profile returned ${response.status}`);
        }

        const profile = await response.json();

        setText("tagline", profile.tagline);
        setText("status", profile.status);
        setText("mood", profile.mood);
        setText("location", profile.location);
        setText("about", profile.about);
        setText("mission", profile.mission);

        const email = document.getElementById("email-link");

        if (email && profile.email) {
            email.href = `mailto:${profile.email}`;
        }

        renderModules(profile.modules || fallbackModules);
    } catch (error) {
        console.warn("Using embedded profile data:", error);
        renderModules(fallbackModules);
    }
}

function updateClock() {
    const clock = document.getElementById("browser-clock");

    if (!clock) {
        return;
    }

    clock.textContent = new Intl.DateTimeFormat(undefined, {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit"
    }).format(new Date());
}

function updateVisitorCounter() {
    const key = "maxwell_profile_local_visits";
    const counter = document.getElementById("visitor-counter");

    if (!counter) {
        return;
    }

    let visits = Number.parseInt(localStorage.getItem(key) || "0", 10);

    if (!Number.isFinite(visits)) {
        visits = 0;
    }

    visits += 1;
    localStorage.setItem(key, String(visits));
    counter.textContent = String(visits).padStart(6, "0");
}

function updateModifiedDate() {
    const target = document.getElementById("last-updated");

    if (!target) {
        return;
    }

    const modified = new Date(document.lastModified);

    target.textContent = `Last updated ${modified.toLocaleDateString()}`;
}

loadProfile();
updateVisitorCounter();
updateModifiedDate();
updateClock();
setInterval(updateClock, 1000);
