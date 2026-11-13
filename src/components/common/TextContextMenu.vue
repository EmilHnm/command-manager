<template>
  <Teleport to="body">
    <div
      v-if="visible"
      ref="menuEl"
      class="text-context-menu"
      :style="{ left: `${position.x}px`, top: `${position.y}px` }"
      role="menu"
      @contextmenu.prevent.stop
      @pointerdown.stop
    >
      <button
        v-if="mode === 'input' && !isReadOnly"
        type="button"
        class="tcm-item"
        role="menuitem"
        :disabled="!hasSelection"
        @click="handleCut"
      >
        <Scissors :size="13" class="tcm-icon" />
        <span class="tcm-label">Cắt</span>
        <span class="tcm-shortcut">Ctrl+X</span>
      </button>

      <button
        v-if="canCopy"
        type="button"
        class="tcm-item"
        role="menuitem"
        :disabled="copyDisabled"
        @click="handleCopy"
      >
        <Copy :size="13" class="tcm-icon" />
        <span class="tcm-label">{{ copyLabel }}</span>
        <span class="tcm-shortcut">Ctrl+C</span>
      </button>

      <button
        v-if="mode === 'input' && !isReadOnly"
        type="button"
        class="tcm-item"
        role="menuitem"
        @click="handlePaste"
      >
        <ClipboardPaste :size="13" class="tcm-icon" />
        <span class="tcm-label">Dán</span>
        <span class="tcm-shortcut">Ctrl+V</span>
      </button>

      <button
        v-if="canSelectAll"
        type="button"
        class="tcm-item"
        role="menuitem"
        @click="handleSelectAll"
      >
        <CheckSquare :size="13" class="tcm-icon" />
        <span class="tcm-label">{{ selectAllLabel }}</span>
        <span class="tcm-shortcut">Ctrl+A</span>
      </button>

      <div v-if="mode === 'input' && !isReadOnly && hasSelection" class="tcm-separator" />

      <button
        v-if="mode === 'input' && !isReadOnly && hasSelection"
        type="button"
        class="tcm-item tcm-danger"
        role="menuitem"
        @click="handleDelete"
      >
        <Trash2 :size="13" class="tcm-icon" />
        <span class="tcm-label">Xóa</span>
        <span class="tcm-shortcut">Del</span>
      </button>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import { CheckSquare, ClipboardPaste, Copy, Scissors, Trash2 } from 'lucide-vue-next';
import { ipcClient } from '@/ipc/client';

type MenuMode = 'input' | 'selection' | 'block';

const visible = ref(false);
const menuEl = ref<HTMLElement | null>(null);
const position = ref({ x: 0, y: 0 });
const mode = ref<MenuMode>('selection');

const targetEl = ref<HTMLElement | null>(null);
const selectedText = ref('');
const blockText = ref('');
const hasSelection = ref(false);
const isReadOnly = ref(false);

const canCopy = computed(() => {
  if (mode.value === 'input') return true;
  if (mode.value === 'selection') return true;
  if (mode.value === 'block') return Boolean(blockText.value);
  return false;
});

const copyDisabled = computed(() => {
  if (mode.value === 'input') return !hasSelection.value;
  if (mode.value === 'selection') return !selectedText.value;
  if (mode.value === 'block') return !blockText.value;
  return false;
});

const copyLabel = computed(() => {
  if (mode.value === 'block' && !hasSelection.value) return 'Sao chép nội dung';
  return 'Sao chép';
});

const canSelectAll = computed(() => {
  if (mode.value === 'input') return true;
  if (mode.value === 'block') return true;
  return false;
});

const selectAllLabel = computed(() => {
  if (mode.value === 'block') return 'Chọn toàn bộ nội dung';
  return 'Chọn tất cả';
});

const place = async (clientX: number, clientY: number) => {
  await nextTick();
  const el = menuEl.value;
  if (!el) return;
  const { innerWidth: vw, innerHeight: vh } = window;
  const { offsetWidth: mw, offsetHeight: mh } = el;
  let x = clientX;
  let y = clientY;
  if (x + mw > vw - 8) x = Math.max(8, vw - mw - 8);
  if (y + mh > vh - 8) y = Math.max(8, vh - mh - 8);
  position.value = { x, y };
};

const COPYABLE_BLOCK_SELECTOR = [
  '.hero-desc-text',
  '.task-description',
  '.run-item-desc',
  '.hero-title',
  '.review-alert-box',
  '.alert-content',
  '.alert-file',
  '.handoff-box',
  '.handoff-text',
  '.lc-text',
  '.lc-msg',
  '.lc-hint',
  '.run-note',
  '.scope-warning-box',
  '.scope-file-tag',
  '.verify-box',
  '.verify-comment',
  '.verify-detail',
  '.verify-review',
  '.diff-preview',
  '.diff-code',
  '.line',
  'pre',
  'code',
  '[data-copyable]',
].join(', ');

const open = (event: MouseEvent) => {
  const target = event.target as HTMLElement | null;
  if (!target) return;

  targetEl.value = target;

  const isInput =
    target instanceof HTMLInputElement &&
    ['text', 'search', 'url', 'tel', 'password', 'email', 'number'].includes(target.type || 'text');
  const isTextarea = target instanceof HTMLTextAreaElement;
  const isContentEditable = target.isContentEditable;

  if (isInput || isTextarea || isContentEditable) {
    mode.value = 'input';
    const input = target as HTMLInputElement | HTMLTextAreaElement;
    isReadOnly.value = Boolean(input.readOnly || input.disabled);

    if (isInput || isTextarea) {
      const start = input.selectionStart ?? 0;
      const end = input.selectionEnd ?? 0;
      hasSelection.value = end > start;
      selectedText.value = hasSelection.value ? input.value.substring(start, end) : '';
    } else {
      const sel = window.getSelection()?.toString() ?? '';
      hasSelection.value = sel.length > 0;
      selectedText.value = sel;
    }

    visible.value = true;
    void place(event.clientX, event.clientY);
    setupListeners(true);
    return;
  }

  // Check general text selection
  const selStr = window.getSelection()?.toString() ?? '';
  if (selStr.trim().length > 0) {
    mode.value = 'selection';
    hasSelection.value = true;
    selectedText.value = selStr;
    visible.value = true;
    void place(event.clientX, event.clientY);
    setupListeners(true);
    return;
  }

  // Check if inside a designated copyable block
  const block = target.closest(COPYABLE_BLOCK_SELECTOR) as HTMLElement | null;
  if (block) {
    const text = (block.innerText || block.textContent || '').trim();
    if (text) {
      mode.value = 'block';
      targetEl.value = block;
      hasSelection.value = false;
      blockText.value = text;
      visible.value = true;
      void place(event.clientX, event.clientY);
      setupListeners(true);
      return;
    }
  }

  // Otherwise, no context menu for plain background
  close();
};

const close = () => {
  visible.value = false;
  setupListeners(false);
};

const handleCut = async () => {
  if (mode.value === 'input' && targetEl.value) {
    const input = targetEl.value as HTMLInputElement | HTMLTextAreaElement;
    const start = input.selectionStart ?? 0;
    const end = input.selectionEnd ?? 0;
    const text = input.value.substring(start, end);
    if (text) {
      await ipcClient.writeClipboardText(text);
      input.setRangeText('', start, end, 'end');
      input.dispatchEvent(new Event('input', { bubbles: true }));
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
  }
  close();
};

const handleCopy = async () => {
  if (mode.value === 'input' && targetEl.value) {
    const input = targetEl.value as HTMLInputElement | HTMLTextAreaElement;
    const start = input.selectionStart ?? 0;
    const end = input.selectionEnd ?? 0;
    const text = input.value.substring(start, end);
    if (text) await ipcClient.writeClipboardText(text);
  } else if (mode.value === 'selection') {
    const text = selectedText.value || window.getSelection()?.toString() || '';
    if (text) await ipcClient.writeClipboardText(text);
  } else if (mode.value === 'block') {
    const text = blockText.value || (targetEl.value?.innerText ?? '').trim();
    if (text) await ipcClient.writeClipboardText(text);
  }
  close();
};

const handlePaste = async () => {
  if (mode.value === 'input' && targetEl.value && !isReadOnly.value) {
    const input = targetEl.value as HTMLInputElement | HTMLTextAreaElement;
    const pasteText = await ipcClient.readClipboardText();
    if (pasteText) {
      const start = input.selectionStart ?? 0;
      const end = input.selectionEnd ?? 0;
      input.setRangeText(pasteText, start, end, 'end');
      input.dispatchEvent(new Event('input', { bubbles: true }));
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
  }
  close();
};

const handleSelectAll = () => {
  if (mode.value === 'input' && targetEl.value) {
    (targetEl.value as HTMLInputElement | HTMLTextAreaElement).select?.();
  } else if (mode.value === 'block' && targetEl.value) {
    const range = document.createRange();
    range.selectNodeContents(targetEl.value);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
  }
  close();
};

const handleDelete = () => {
  if (mode.value === 'input' && targetEl.value && !isReadOnly.value) {
    const input = targetEl.value as HTMLInputElement | HTMLTextAreaElement;
    const start = input.selectionStart ?? 0;
    const end = input.selectionEnd ?? 0;
    if (end > start) {
      input.setRangeText('', start, end, 'end');
      input.dispatchEvent(new Event('input', { bubbles: true }));
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
  }
  close();
};

const onPointerDownOutside = (e: PointerEvent) => {
  if (menuEl.value && !menuEl.value.contains(e.target as Node)) {
    close();
  }
};

const onKeyDown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') close();
};

let listening = false;
const setupListeners = (enable: boolean) => {
  if (enable === listening) return;
  listening = enable;
  if (enable) {
    setTimeout(() => {
      window.addEventListener('pointerdown', onPointerDownOutside, { capture: true });
      window.addEventListener('keydown', onKeyDown, { capture: true });
      window.addEventListener('blur', close);
      window.addEventListener('resize', close);
    });
  } else {
    window.removeEventListener('pointerdown', onPointerDownOutside, { capture: true });
    window.removeEventListener('keydown', onKeyDown, { capture: true });
    window.removeEventListener('blur', close);
    window.removeEventListener('resize', close);
  }
};

onBeforeUnmount(() => setupListeners(false));

defineExpose({
  open,
  close,
});
</script>

