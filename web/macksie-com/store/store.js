const productButtons = document.querySelectorAll('.store-interest');
const selectedProduct = document.getElementById('selected-product');
const sourceInput = document.getElementById('store-source');
const submitButton = document.getElementById('store-submit');
const emailInput = document.getElementById('store-email');
const storeForm = document.getElementById('store-form');
const storeStatus = document.getElementById('store-status');
let interestSent = false;
productButtons.forEach((button) => button.addEventListener('click', () => {
    const product = button.dataset.product;
    document.querySelectorAll('.store-interest.is-selected').forEach((other) => { other.classList.remove('is-selected'); other.setAttribute('aria-pressed', 'false'); });
    button.classList.add('is-selected');
    button.setAttribute('aria-pressed', 'true');
    selectedProduct.textContent = button.dataset.label;
    sourceInput.value = `macksie.com/store:${product}`;
    interestSent = false;
    submitButton.disabled = false;
    submitButton.textContent = 'Send my interest';
    storeStatus.textContent = '';
    document.getElementById('shop-interest').scrollIntoView({ behavior: 'smooth', block: 'center' });
    window.setTimeout(() => emailInput.focus({ preventScroll: true }), 450);
}));
storeForm.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (!sourceInput.value.includes(':')) return;
    submitButton.disabled = true;
    submitButton.textContent = 'Sending…';
    storeStatus.className = 'store-status';
    try {
        const response = await fetch(storeForm.action, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: emailInput.value.trim(), source: sourceInput.value }) });
        const result = await response.json();
        if (!response.ok || !result.ok) throw new Error(result.message || 'Could not send your interest right now.');
        storeStatus.classList.add('store-status--success');
        storeStatus.textContent = 'Got it. Your interest reached the Macksie project inbox. No order has been placed.';
        emailInput.value = '';
        selectedProduct.textContent = `${selectedProduct.textContent} · interest sent`;
        interestSent = true;
    } catch (error) {
        storeStatus.classList.add('store-status--error');
        storeStatus.textContent = error.message || 'Network error. Please try again.';
    } finally {
        submitButton.disabled = interestSent;
        submitButton.textContent = interestSent ? 'Interest sent' : 'Send my interest';
    }
});
