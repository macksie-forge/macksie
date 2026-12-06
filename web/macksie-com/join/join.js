document.getElementById('join-signup')?.addEventListener('submit', async function (event) {
    event.preventDefault();
    const form = this;
    const button = form.querySelector('button[type="submit"]');
    const status = document.getElementById('join-signup-status');
    button.disabled = true;
    button.textContent = 'Sending…';
    try {
        const response = await fetch(form.action, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ email: form.email.value.trim(), source: form.source.value })
        });
        const result = await response.json();
        if (!response.ok || !result.ok) throw new Error(result.message || 'Could not save your email right now.');
        status.textContent = 'You’re on the list. We’ll send occasional project updates.';
        form.email.value = '';
        button.textContent = 'You’re on the list';
    } catch (error) {
        status.textContent = error.message || 'Could not connect. Please try again.';
        button.disabled = false;
        button.textContent = 'Get project updates';
    }
});
