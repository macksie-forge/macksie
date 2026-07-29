"use strict";

const fallbackModules = [
    { name: "Com", description: "Private communion.", status: "UNDER SIEGE OF WORK" },
    { name: "Files", description: "Thy own cloud.", status: "FORETOLD" },
    { name: "Music", description: "Creator-owned minstrelsy.", status: "FORETOLD" },
    { name: "Video", description: "Creator-owned moving pictures.", status: "FORETOLD" },
    { name: "Arcade", description: "Games and netplay.", status: "FORETOLD" },
    { name: "Software", description: "Open software.", status: "FORETOLD" },
    { name: "Pay", description: "Lightning payments.", status: "FORETOLD" },
    { name: "Relay", description: "Emergency communion.", status: "AWAITING ITS HOUR" }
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
        link.href = "#directory";
        link.textContent = module.name;
        link.setAttribute("aria-disabled", "true");
        link.title = `${module.name} is ${module.status.toLowerCase()}`;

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
        const response = await fetch("/api/profile", {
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

function formatTimestamp(unixSeconds) {
    return new Date(unixSeconds * 1000).toLocaleString();
}

function setFormMessage(id, text, ok) {
    const element = document.getElementById(id);

    if (!element) {
        return;
    }

    element.textContent = text;
    element.className = `form-message ${ok ? "ok" : "err"}`;
}

// -- Wall (posts) ---------------------------------------------------------

function renderWall(posts) {
    const feed = document.getElementById("wall-feed");

    if (!feed) {
        return;
    }

    feed.replaceChildren();

    if (!posts.length) {
        const empty = document.createElement("p");
        empty.className = "wall-empty";
        empty.textContent = "The wall stands bare — no word yet inscribed.";
        feed.append(empty);
        return;
    }

    posts.forEach((post) => {
        const entry = document.createElement("article");
        entry.className = "blog-entry";

        const time = document.createElement("time");
        time.textContent = formatTimestamp(post.created_at);

        const wrapper = document.createElement("div");
        const body = document.createElement("p");
        body.textContent = post.body;

        if (post.visibility !== "public") {
            const badge = document.createElement("small");
            badge.className = "visibility-badge";
            badge.textContent = post.visibility.toUpperCase();
            wrapper.append(badge);
        }

        wrapper.append(body);
        entry.append(time, wrapper);
        feed.append(entry);
    });
}

async function loadWall() {
    try {
        const response = await fetch("/api/posts?handle=maxwell", {
            cache: "no-store"
        });

        if (!response.ok) {
            throw new Error(`Posts returned ${response.status}`);
        }

        const body = await response.json();
        renderWall(body.posts || []);
    } catch (error) {
        console.warn("Could not load the wall:", error);
    }
}

async function submitPost() {
    const textarea = document.getElementById("compose-body");
    const text = textarea.value.trim();

    if (!text) {
        setFormMessage("compose-message", "Speak thy mind ere thou post.", false);
        return;
    }

    try {
        const response = await fetch("/api/posts", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ body: text, visibility: "public" })
        });

        const responseBody = await response.json();

        if (!response.ok) {
            throw new Error(responseBody.error || `HTTP ${response.status}`);
        }

        textarea.value = "";
        setFormMessage("compose-message", "Inscribed upon the wall.", true);
        await loadWall();
    } catch (error) {
        setFormMessage("compose-message", `The posting failed: ${error.message}`, false);
    }
}

// -- Guestbook --------------------------------------------------------------

function renderGuestbook(entries) {
    const container = document.getElementById("guestbook-entries");

    if (!container) {
        return;
    }

    container.replaceChildren();

    if (!entries.length) {
        const empty = document.createElement("p");
        empty.className = "wall-empty";
        empty.textContent = "No pilgrim has yet signed the guestbook.";
        container.append(empty);
        return;
    }

    entries.forEach((entry) => {
        const box = document.createElement("div");
        box.className = "guestbook-entry";

        const name = document.createElement("strong");
        name.textContent = entry.name;

        const message = document.createElement("p");
        message.textContent = entry.message;

        box.append(name, message);
        container.append(box);
    });
}

async function loadGuestbook() {
    try {
        const response = await fetch("/api/guestbook?handle=maxwell", {
            cache: "no-store"
        });

        if (!response.ok) {
            throw new Error(`Guestbook returned ${response.status}`);
        }

        const body = await response.json();
        renderGuestbook(body.entries || []);
    } catch (error) {
        console.warn("Could not load the guestbook:", error);
    }
}

async function submitGuestbookEntry(event) {
    event.preventDefault();

    const name = document.getElementById("guestbook-name");
    const message = document.getElementById("guestbook-message");

    try {
        const response = await fetch("/api/guestbook?handle=maxwell", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
                name: name.value.trim(),
                message: message.value.trim()
            })
        });

        const responseBody = await response.json();

        if (!response.ok) {
            throw new Error(responseBody.error || `HTTP ${response.status}`);
        }

        name.value = "";
        message.value = "";
        setFormMessage("guestbook-form-message", "Signed. Many thanks, good pilgrim!", true);
        await loadGuestbook();
    } catch (error) {
        setFormMessage(
            "guestbook-form-message",
            `The signing failed: ${error.message}`,
            false
        );
    }
}

// -- Auth -------------------------------------------------------------------

function showComposeUI(loggedIn) {
    const loginBox = document.getElementById("login-box");
    const composeBox = document.getElementById("compose-box");

    if (loginBox) {
        loginBox.hidden = loggedIn;
    }

    if (composeBox) {
        composeBox.hidden = !loggedIn;
    }
}

async function checkSession() {
    try {
        const response = await fetch("/api/auth/me", { cache: "no-store" });
        showComposeUI(response.ok);
    } catch (error) {
        showComposeUI(false);
    }
}

async function login() {
    const password = document.getElementById("login-password");

    try {
        const response = await fetch("/api/auth/login", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ handle: "maxwell", password: password.value })
        });

        const body = await response.json();

        if (!response.ok) {
            throw new Error(body.error || `HTTP ${response.status}`);
        }

        password.value = "";
        setFormMessage("login-message", "", true);
        showComposeUI(true);
        await loadWall();
    } catch (error) {
        setFormMessage("login-message", `The seal was not accepted: ${error.message}`, false);
    }
}

async function logout() {
    await fetch("/api/auth/logout", { method: "POST" });
    showComposeUI(false);
    await loadWall();
}

function wireEvents() {
    const loginButton = document.getElementById("login-button");
    const composeSubmit = document.getElementById("compose-submit");
    const logoutButton = document.getElementById("logout-button");
    const guestbookForm = document.getElementById("guestbook-form");

    if (loginButton) {
        loginButton.addEventListener("click", login);
    }

    if (composeSubmit) {
        composeSubmit.addEventListener("click", submitPost);
    }

    if (logoutButton) {
        logoutButton.addEventListener("click", logout);
    }

    if (guestbookForm) {
        guestbookForm.addEventListener("submit", submitGuestbookEntry);
    }
}

loadProfile();
updateVisitorCounter();
updateModifiedDate();
updateClock();
setInterval(updateClock, 1000);

wireEvents();
checkSession();
loadWall();
loadGuestbook();
