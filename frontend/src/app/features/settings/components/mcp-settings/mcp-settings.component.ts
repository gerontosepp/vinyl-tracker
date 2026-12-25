import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { firstValueFrom } from 'rxjs';
import { LucideCopy, LucideKeyRound, LucidePlus, LucideTrash2 } from '@lucide/angular';
import { ApiService } from '../../../../core/services/api.service';
import { LanguageService } from '../../../../core/services/language.service';
import { ToastService } from '../../../../core/services/toast.service';
import { TranslatePipe } from '../../../../core/pipes/translate.pipe';
import { CreatedMcpToken, McpTokenInfo } from '../../../../core/types';
import { getErrorMessage, getErrorStatus } from '../../../../core/utils/error';

/**
 * Personal MCP access tokens for the embedded `/api/mcp` endpoint. The plaintext token is shown
 * exactly once after creation and can be revoked later without leaving the settings page.
 */
@Component({
  selector: 'app-mcp-settings',
  standalone: true,
  imports: [FormsModule, TranslatePipe, LucideCopy, LucideKeyRound, LucidePlus, LucideTrash2],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="bg-white dark:bg-slate-800 rounded-2xl shadow-sm border border-slate-200/50 dark:border-slate-600 p-6 transition-colors"
    >
      <h3 class="text-lg font-bold text-slate-900 dark:text-slate-100 mb-2 flex items-center gap-2">
        <svg lucideKeyRound [size]="18"></svg>
        {{ 'mcp.title' | translate }}
      </h3>
      <p class="text-sm text-slate-500 dark:text-slate-400 mb-5 font-medium">
        {{ 'mcp.desc' | translate }}
      </p>

      <div
        class="mb-5 p-3 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-1.5 text-xs"
      >
        <p class="font-semibold text-slate-700 dark:text-slate-300">
          {{ 'mcp.endpointTitle' | translate }}
        </p>
        <p class="text-slate-500 dark:text-slate-400">{{ 'mcp.endpointDesc' | translate }}</p>
        <code
          class="block break-all font-mono text-slate-800 dark:text-slate-200 bg-white dark:bg-slate-800 rounded-lg px-2 py-1.5 border border-slate-200 dark:border-slate-700"
          data-testid="mcp-endpoint-url"
          >{{ endpointUrl }}</code
        >
        <pre
          class="font-mono text-slate-700 dark:text-slate-300 bg-white dark:bg-slate-800 rounded-lg px-2 py-1.5 border border-slate-200 dark:border-slate-700 whitespace-pre-wrap break-all"
          >{{ configExample }}</pre
        >
      </div>

      @if (createdToken(); as created) {
        <div
          class="mb-5 p-4 rounded-xl bg-amber-50 dark:bg-amber-900/20 border border-amber-300 dark:border-amber-800 space-y-2"
          data-testid="mcp-token-created"
        >
          <p class="text-sm font-bold text-amber-900 dark:text-amber-200">
            {{ 'mcp.oneTimeTitle' | translate }}
          </p>
          <p class="text-xs text-amber-800 dark:text-amber-300">
            {{ 'mcp.oneTimeDesc' | translate }}
          </p>
          <code
            class="block break-all font-mono text-sm text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-800 rounded-lg px-3 py-2 border border-amber-300 dark:border-amber-700"
            data-testid="mcp-created-token"
            >{{ created.token }}</code
          >
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              (click)="copyToken()"
              data-testid="mcp-copy-token"
              class="text-xs px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-600 bg-white dark:bg-slate-800 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-700 flex items-center gap-1.5 cursor-pointer"
            >
              <svg lucideCopy [size]="12"></svg>
              {{ 'mcp.copy' | translate }}
            </button>
            <button
              type="button"
              (click)="closeCreated()"
              data-testid="mcp-close-token"
              class="text-xs px-3 py-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 cursor-pointer"
            >
              {{ 'mcp.close' | translate }}
            </button>
          </div>
        </div>
      }

      @if (loading()) {
        <p class="text-sm text-slate-400 mb-4">{{ 'mcp.loading' | translate }}</p>
      } @else if (tokens().length === 0) {
        <p class="text-sm text-slate-400 mb-4">{{ 'mcp.empty' | translate }}</p>
      } @else {
        <ul class="divide-y divide-slate-200 dark:divide-slate-700 mb-5">
          @for (token of tokens(); track token.id) {
            <li class="py-3">
              <div class="flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <p class="font-semibold text-slate-900 dark:text-slate-100 truncate">
                    {{ token.name }}
                  </p>
                  <p class="text-xs text-slate-500 dark:text-slate-400 font-mono">
                    {{ token.prefix }}…
                  </p>
                  <p class="text-xs text-slate-500 dark:text-slate-400">
                    {{ 'mcp.createdLabel' | translate }} {{ formatDate(token.createdAt) }} ·
                    {{
                      token.lastUsedAt
                        ? ('mcp.lastUsedLabel' | translate) + ' ' + formatDate(token.lastUsedAt)
                        : ('mcp.neverUsed' | translate)
                    }}
                  </p>
                </div>
                <button
                  type="button"
                  (click)="startRemove(token.id)"
                  [disabled]="busy()"
                  data-testid="mcp-token-revoke"
                  class="shrink-0 text-xs px-2 py-1 rounded-lg border border-red-300 dark:border-red-800 text-red-700 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20 flex items-center gap-1 cursor-pointer disabled:opacity-50"
                >
                  <svg lucideTrash2 [size]="12"></svg>
                  {{ 'mcp.revoke' | translate }}
                </button>
              </div>

              @if (removingId() === token.id) {
                <div
                  class="mt-3 p-3 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-2"
                >
                  <p class="block text-xs font-semibold text-slate-600 dark:text-slate-300">
                    {{ 'mcp.revokeConfirm' | translate }}
                  </p>
                  <div class="flex flex-wrap gap-2">
                    <button
                      type="button"
                      (click)="confirmRemove(token.id)"
                      [disabled]="busy()"
                      data-testid="mcp-token-revoke-confirm"
                      class="bg-red-600 hover:bg-red-700 text-white text-sm font-bold px-3 py-2 rounded-lg disabled:opacity-40 cursor-pointer"
                    >
                      {{ 'mcp.revokeConfirmButton' | translate }}
                    </button>
                    <button
                      type="button"
                      (click)="cancelRemove()"
                      data-testid="mcp-token-revoke-cancel"
                      class="text-sm px-3 py-2 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                    >
                      {{ 'mcp.cancel' | translate }}
                    </button>
                  </div>
                </div>
              }
            </li>
          }
        </ul>
      }

      <form
        (ngSubmit)="create()"
        class="p-4 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-3"
      >
        <div>
          <h4 class="font-semibold text-slate-700 dark:text-slate-300">
            {{ 'mcp.createTitle' | translate }}
          </h4>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            {{ 'mcp.createDesc' | translate }}
          </p>
        </div>
        <div class="flex flex-col sm:flex-row gap-2">
          <input
            type="text"
            name="mcpTokenName"
            [(ngModel)]="newName"
            maxlength="100"
            autocomplete="off"
            data-testid="mcp-token-name"
            [attr.aria-label]="'mcp.namePlaceholder' | translate"
            [placeholder]="'mcp.namePlaceholder' | translate"
            class="flex-1 border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
          />
          <button
            type="submit"
            [disabled]="busy() || !newName.trim()"
            data-testid="mcp-token-create"
            class="bg-indigo-600 hover:bg-indigo-700 text-white font-bold px-4 py-2 rounded-lg disabled:opacity-40 cursor-pointer flex items-center justify-center gap-2"
          >
            <svg lucidePlus [size]="16"></svg>
            {{ (busy() ? 'mcp.creating' : 'mcp.create') | translate }}
          </button>
        </div>
      </form>
    </div>
  `,
})
export class McpSettingsComponent {
  private readonly api = inject(ApiService);
  private readonly toast = inject(ToastService);
  readonly language = inject(LanguageService);

  readonly tokens = signal<McpTokenInfo[]>([]);
  readonly loading = signal(true);
  readonly busy = signal(false);
  readonly removingId = signal<number | null>(null);
  readonly createdToken = signal<CreatedMcpToken | null>(null);

  readonly endpointUrl = `${window.location.origin}/api/mcp`;
  get configExample(): string {
    return this.language.translate('mcp.configExample');
  }

  newName = '';

  constructor() {
    void this.load();
  }

  async load(): Promise<void> {
    this.loading.set(true);
    try {
      this.tokens.set(await firstValueFrom(this.api.listMcpTokens()));
    } catch (error) {
      this.toast.showToast(
        getErrorMessage(error, this.language.translate('mcp.loadError')),
        'error'
      );
    } finally {
      this.loading.set(false);
    }
  }

  formatDate(value: string): string {
    const locale = this.language.language() === 'de' ? 'de-DE' : 'en-US';
    return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(
      new Date(value)
    );
  }

  async create(): Promise<void> {
    const name = this.newName.trim();
    if (this.busy() || !name) return;
    this.busy.set(true);
    try {
      const created = await firstValueFrom(this.api.createMcpToken(name));
      this.createdToken.set(created);
      this.newName = '';
      this.toast.showToast(this.language.translate('mcp.created'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(this.createErrorMessage(error), 'error');
    } finally {
      this.busy.set(false);
    }
  }

  closeCreated(): void {
    this.createdToken.set(null);
  }

  async copyToken(): Promise<void> {
    const created = this.createdToken();
    if (!created) return;
    try {
      await navigator.clipboard.writeText(created.token);
      this.toast.showToast(this.language.translate('mcp.copied'), 'success');
    } catch {
      this.toast.showToast(this.language.translate('mcp.copyError'), 'error');
    }
  }

  startRemove(id: number): void {
    this.removingId.set(id);
  }

  cancelRemove(): void {
    this.removingId.set(null);
  }

  async confirmRemove(id: number): Promise<void> {
    if (this.busy()) return;
    this.busy.set(true);
    try {
      await firstValueFrom(this.api.revokeMcpToken(id));
      this.removingId.set(null);
      this.toast.showToast(this.language.translate('mcp.revoked'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(
        getErrorMessage(error, this.language.translate('mcp.revokeError')),
        'error'
      );
    } finally {
      this.busy.set(false);
    }
  }

  private createErrorMessage(error: unknown): string {
    if (getErrorStatus(error) === 409) {
      return this.language.translate('mcp.tooManyTokens');
    }
    if (getErrorStatus(error) === 400) {
      return this.language.translate('mcp.invalidName');
    }
    return getErrorMessage(error, this.language.translate('mcp.createError'));
  }
}
