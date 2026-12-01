// Native custom elements work in MiniJinja, plain HTML and client-side applications.
class MediaLibraryUpload extends HTMLElement {
    connectedCallback() {
        if (this.initialized) {
            this.form?.addEventListener('submit', this.onSubmit);
            return;
        }
        this.initialized = true;
        this.items = this.items || [];
        this.pending = false;
        this.classList.add('media-upload');
        const fieldset = document.createElement('fieldset');
        const legend = document.createElement('legend');
        legend.textContent = this.getAttribute('label') || 'Attachments';
        this.file = document.createElement('input');
        this.file.type = 'file';
        this.file.multiple = this.hasAttribute('multiple') || this.localName === 'media-library-collection';
        this.file.accept = this.getAttribute('accept') || '';
        this.file.setAttribute('aria-label', `Choose files for ${legend.textContent}`);
        this.file.addEventListener('change', () => this.upload());
        this.list = document.createElement('ol');
        this.empty = document.createElement('p');
        this.empty.className = 'media-empty';
        this.empty.textContent = 'No files added. Choose a file to upload.';
        this.status = document.createElement('p');
        this.status.setAttribute('role', 'status');
        this.error = document.createElement('p');
        this.error.setAttribute('role', 'alert');
        this.hiddenInput = document.createElement('input');
        this.hiddenInput.type = 'hidden';
        this.hiddenInput.name = this.getAttribute('name') || 'media';
        fieldset.append(legend, this.file, this.empty, this.list, this.status, this.error, this.hiddenInput);
        this.append(fieldset);
        this.form = this.closest('form');
        this.onSubmit = event => {
            if (this.pending) {
                event.preventDefault();
                this.error.textContent = 'Wait for the upload to finish before saving.';
            }
        };
        this.form?.addEventListener('submit', this.onSubmit);
        this.render();
    }

    disconnectedCallback() {
        this.form?.removeEventListener('submit', this.onSubmit);
    }

    // Set already-authorized persisted items from the application's controller.
    set value(items) {
        this.items = structuredClone(items);
        if (this.initialized) this.render();
    }

    get value() { return structuredClone(this.items || []); }

    async post(url, body, json = false) {
        const headers = { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' };
        const csrf = document.querySelector('meta[name=csrf-token]')?.content;
        if (csrf) headers['X-CSRF-TOKEN'] = csrf;
        if (json) headers['Content-Type'] = 'application/json';
        const response = await fetch(url, { method: 'POST', credentials: 'same-origin', headers, body: json ? JSON.stringify(body) : body });
        const data = await response.json();
        if (!response.ok) throw new Error(data.message || `Upload failed (${response.status}). Try again.`);
        return data;
    }

    async upload() {
        if (this.pending) return;
        const files = [...this.file.files];
        if (!files.length) return;
        if (!this.file.multiple && this.items.length) {
            this.error.textContent = 'Remove the current file before choosing another.';
            this.file.value = '';
            return;
        }
        this.pending = true;
        this.file.disabled = true;
        this.error.textContent = '';
        this.status.textContent = 'Uploading files…';
        this.setAttribute('aria-busy', 'true');
        try {
            for (const file of files) {
                const body = new FormData();
                body.append('file', file);
                body.append('name', file.name.replace(/\.[^.]+$/, ''));
                const data = await this.post(this.getAttribute('upload-url') || '/media-library/uploads', body);
                this.items.push({ ...data, temporary: true, order: this.items.length + 1 });
                this.render();
            }
            this.status.textContent = 'Files uploaded. Save the form to keep them.';
        } catch (error) {
            this.error.textContent = error.message;
            this.status.textContent = '';
        } finally {
            this.pending = false;
            this.file.disabled = false;
            this.file.value = '';
            this.removeAttribute('aria-busy');
            this.render();
        }
    }

    changed() {
        this.hiddenInput.value = JSON.stringify(this.items.map(({ uuid, name, custom_properties }, index) => ({ uuid, name, custom_properties: custom_properties || {}, order: index + 1 })));
        this.dispatchEvent(new CustomEvent('media-change', { bubbles: true, detail: this.value }));
    }

    render() {
        this.file.disabled = this.pending;
        this.list.replaceChildren();
        this.empty.hidden = this.items.length > 0;
        this.items.forEach((item, index) => {
            const row = document.createElement('li');
            const preview = document.createElement('span');
            if (item.preview_url) {
                const url = new URL(item.preview_url, location.href);
                if (['http:', 'https:'].includes(url.protocol)) {
                    const image = document.createElement('img');
                    image.src = url.href;
                    image.alt = '';
                    preview.append(image);
                }
            }
            const fields = document.createElement('div');
            fields.className = 'media-fields';
            const label = document.createElement('label');
            label.textContent = 'File name';
            const name = document.createElement('input');
            name.type = 'text';
            name.value = item.name;
            name.addEventListener('input', () => { item.name = name.value; this.changed(); });
            label.append(name);
            const customFields = document.createElement('div');
            if (this.localName === 'media-library-collection') {
                for (const property of (this.getAttribute('properties') || '').split(',').filter(Boolean)) {
                    const label = document.createElement('label');
                    label.textContent = property;
                    const input = document.createElement('input');
                    input.type = 'text';
                    input.value = item.custom_properties?.[property] || '';
                    input.addEventListener('input', () => {
                        item.custom_properties ||= {};
                        item.custom_properties[property] = input.value;
                        this.changed();
                    });
                    label.append(input);
                    customFields.append(label);
                }
            }
            const size = document.createElement('p');
            size.className = 'media-size';
            size.textContent = `${Math.ceil(item.size / 1024)} KB`;
            const actions = document.createElement('div');
            actions.className = 'media-actions';
            const button = (text, action) => {
                const control = document.createElement('button');
                control.type = 'button';
                control.textContent = text;
                control.disabled = this.pending;
                control.setAttribute('aria-label', `${text}: ${item.name}`);
                control.addEventListener('click', action);
                actions.append(control);
                return control;
            };
            if (this.localName === 'media-library-collection') {
                for (const [text, delta] of [['Move up', -1], ['Move down', 1]]) {
                    const target = index + delta;
                    const control = button(text, () => {
                        [this.items[index], this.items[target]] = [this.items[target], this.items[index]];
                        this.render();
                        this.list.children[target].querySelector('button').focus();
                    });
                    control.disabled ||= target < 0 || target >= this.items.length;
                }
            }
            button('Remove', async () => {
                if (this.pending) return;
                this.pending = true;
                this.render();
                try {
                    if (item.temporary) await this.post(this.getAttribute('discard-url') || '/media-library/uploads/discard', { uuid: item.uuid }, true);
                    this.items.splice(index, 1);
                    this.status.textContent = 'File removed. Save the form to apply collection changes.';
                    this.error.textContent = '';
                } catch (error) {
                    this.error.textContent = error.message;
                } finally {
                    this.pending = false;
                    this.render();
                    this.file.focus();
                }
            });
            fields.append(label, customFields, size, actions);
            row.append(preview, fields);
            this.list.append(row);
        });
        this.changed();
    }
}
customElements.define('media-library-upload', MediaLibraryUpload);
customElements.define('media-library-collection', class extends MediaLibraryUpload {});
