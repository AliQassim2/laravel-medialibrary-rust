const initialized = new WeakSet();
const resize = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(entries => {
    for (const entry of entries) {
        const image = entry.target.querySelector('img:not([data-media-placeholder])');
        if (image?.srcset && entry.contentRect.width > 0) {
            image.sizes = `${Math.ceil(entry.contentRect.width)}px`;
        }
    }
});

function initialize(wrapper) {
    resize?.observe(wrapper);
    if (initialized.has(wrapper)) return;
    const image = wrapper.querySelector('img:not([data-media-placeholder])');
    const placeholder = wrapper.querySelector('[data-media-placeholder]');
    if (!image || !placeholder) return;
    initialized.add(wrapper);
    const settled = () => {
        const success = image.naturalWidth > 0;
        placeholder.hidden = success;
        wrapper.dataset.mediaState = success ? 'loaded' : 'error';
    };
    image.addEventListener('load', settled);
    image.addEventListener('error', settled);
    if (image.complete) settled();
    else {
        placeholder.hidden = false;
        wrapper.dataset.mediaState = 'loading';
    }
}

function scan(root) {
    if (root.matches?.('[data-media-progressive]')) initialize(root);
    root.querySelectorAll?.('[data-media-progressive]').forEach(initialize);
}
scan(document);
new MutationObserver(records => {
    for (const record of records) {
        for (const node of record.addedNodes) scan(node);
        for (const node of record.removedNodes) {
            if (node.isConnected) continue;
            if (node.matches?.('[data-media-progressive]')) resize?.unobserve(node);
            node.querySelectorAll?.('[data-media-progressive]').forEach(wrapper => resize?.unobserve(wrapper));
        }
    }
}).observe(document, { childList: true, subtree: true });
