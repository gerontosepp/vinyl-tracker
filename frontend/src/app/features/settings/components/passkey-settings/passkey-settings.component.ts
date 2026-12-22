import { ChangeDetectionStrategy, Component, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { firstValueFrom } from 'rxjs';
import { LucidePlus, LucideTrash2 } from '@lucide/angular';
import { ApiService } from '../../../../core/services/api.service';
import { LanguageService } from '../../../../core/services/language.service';
import { WebAuthnService } from '../../../../core/services/webauthn.service';
import { ToastService } from '../../../../core/services/toast.service';
import { TranslatePipe } from '../../../../core/pipes/translate.pipe';
import { PasskeyInfo } from '../../../../core/types';
import { getErrorDetail, getErrorMessage, getErrorStatus } from '../../../../core/utils/error';

/**
 * Passkey management in the settings: list, add and remove passkeys. Adding and removing
 * both re-verify the current password so a stolen session alone cannot enrol or remove one.
 */
@Component({
  selector: 'app-passkey-settings',
  standalone: true,
  imports: [FormsModule, TranslatePipe, LucidePlus, LucideTrash2],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="bg-white dark:bg-slate-800 rounded-2xl shadow-sm border border-slate-200/50 dark:border-slate-600 p-6 transition-colors"
    >
      <h3 class="text-lg font-bold text-slate-900 dark:text-slate-100 mb-2">
        {{ 'passkeys.title' | translate }}
      </h3>
      <p class="text-sm text-slate-500 dark:text-slate-400 mb-5 font-medium">
        {{ 'passkeys.desc' | translate }}
      </p>

      @if (loading()) {
        <p class="text-sm text-slate-400 mb-4">…</p>
      } @else if (passkeys().length === 0) {
        <p class="text-sm text-slate-400 mb-4">{{ 'passkeys.empty' | translate }}</p>
      } @else {
        <ul class="divide-y divide-slate-200 dark:divide-slate-700 mb-5">
          @for (p of passkeys(); track p.id) {
            <li class="py-3">
              <div class="flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <p class="font-semibold text-slate-900 dark:text-slate-100 truncate">{{ p.name }}</p>
                  <p class="text-xs text-slate-500 dark:text-slate-400">
                    {{ 'passkeys.created' | translate }} {{ formatDate(p.createdAt) }} ·
                    {{
                      p.lastUsedAt
                        ? ('passkeys.lastUsed' | translate) + ' ' + formatDate(p.lastUsedAt)
                        : ('passkeys.neverUsed' | translate)
                    }}
                  </p>
                </div>
                <button
                  type="button"
                  (click)="startRemove(p.id)"
                  [disabled]="busy()"
                  data-testid="passkey-remove"
                  class="shrink-0 text-xs px-2 py-1 rounded-lg border border-red-300 dark:border-red-800 text-red-700 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20 flex items-center gap-1 cursor-pointer disabled:opacity-50"
                >
                  <svg lucideTrash2 [size]="12"></svg>
                  {{ 'passkeys.remove' | translate }}
                </button>
              </div>

              @if (removingId() === p.id) {
                <div
                  class="mt-3 p-3 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-2"
                >
                  <p class="block text-xs font-semibold text-slate-600 dark:text-slate-300">
                    {{ 'passkeys.removePasswordPrompt' | translate }}
                  </p>
                  <div class="flex flex-col sm:flex-row gap-2">
                    <input
                      type="password"
                      name="removePassword"
                      [(ngModel)]="removePassword"
                      autocomplete="current-password"
                      [attr.aria-label]="'passkeys.removePasswordPrompt' | translate"
                      [placeholder]="'passkeys.passwordPlaceholder' | translate"
                      class="flex-1 border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
                    />
                    <button
                      type="button"
                      (click)="confirmRemove(p.id)"
                      [disabled]="busy() || !removePassword"
                      data-testid="passkey-remove-confirm"
                      class="bg-red-600 hover:bg-red-700 text-white text-sm font-bold px-3 py-2 rounded-lg disabled:opacity-40 cursor-pointer"
                    >
                      {{ 'passkeys.removeConfirm' | translate }}
                    </button>
                    <button
                      type="button"
                      (click)="cancelRemove()"
                      data-testid="passkey-remove-cancel"
                      class="text-sm px-3 py-2 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                    >
                      {{ 'passkeys.cancel' | translate }}
                    </button>
                  </div>
                </div>
              }
            </li>
          }
        </ul>
      }

      @if (!passkeySupported()) {
        <p class="text-xs text-slate-500 dark:text-slate-400 bg-slate-50 dark:bg-slate-900/40 p-3 rounded-lg">
          {{ 'passkeys.unsupported' | translate }}
        </p>
      } @else {
        <form
          (ngSubmit)="add()"
          class="p-4 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-3"
        >
          <div>
            <h4 class="font-semibold text-slate-700 dark:text-slate-300">
              {{ 'passkeys.addTitle' | translate }}
            </h4>
            <p class="text-xs text-slate-500 dark:text-slate-400">
              {{ 'passkeys.addDesc' | translate }}
            </p>
          </div>
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <input
              type="text"
              name="newPasskeyName"
              [(ngModel)]="newName"
              maxlength="100"
              autocomplete="off"
              [attr.aria-label]="'passkeys.namePlaceholder' | translate"
              [placeholder]="'passkeys.namePlaceholder' | translate"
              class="border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
            />
            <input
              type="password"
              name="newPasskeyPassword"
              [(ngModel)]="newPassword"
              autocomplete="current-password"
              [attr.aria-label]="'passkeys.passwordPlaceholder' | translate"
              [placeholder]="'passkeys.passwordPlaceholder' | translate"
              class="border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
            />
          </div>
          <button
            type="submit"
            [disabled]="busy() || !newPassword"
            class="bg-indigo-600 hover:bg-indigo-700 text-white font-bold px-4 py-2 rounded-lg disabled:opacity-40 cursor-pointer flex items-center gap-2"
          >
            <svg lucidePlus [size]="16"></svg>
            {{ (busy() ? 'passkeys.adding' : 'passkeys.add') | translate }}
          </button>
        </form>
      }
    </div>
  `,
})
export class PasskeySettingsComponent {
  private readonly api = inject(ApiService);
  private readonly toast = inject(ToastService);
  private readonly webAuthn = inject(WebAuthnService);
  readonly language = inject(LanguageService);

  readonly passkeys = signal<PasskeyInfo[]>([]);
  readonly loading = signal<boolean>(true);
  readonly busy = signal<boolean>(false);
  readonly removingId = signal<number | null>(null);
  readonly passkeySupported = signal<boolean>(this.webAuthn.isSupported());

  newName = '';
  newPassword = '';
  removePassword = '';

  constructor() {
    void this.load();
  }

  async load(): Promise<void> {
    this.loading.set(true);
    try {
      this.passkeys.set(await firstValueFrom(this.api.listPasskeys()));
    } catch (error) {
      this.toast.showToast(
        getErrorMessage(error, this.language.translate('passkeys.loadError')),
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

  async add(): Promise<void> {
    if (this.busy() || !this.newPassword) return;
    this.busy.set(true);
    try {
      const challenge = await firstValueFrom(this.api.startPasskeyRegistration(this.newPassword));
      let credential: unknown;
      try {
        credential = await this.webAuthn.register(challenge.options);
      } catch (err) {
        this.toast.showToast(this.webauthnErrorMessage(err, 'passkeys.addError'), 'error');
        return;
      }
      await firstValueFrom(
        this.api.finishPasskeyRegistration(
          challenge.challengeId,
          this.newName.trim() || undefined,
          credential
        )
      );
      this.newName = '';
      this.newPassword = '';
      this.toast.showToast(this.language.translate('passkeys.added'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(this.requestErrorMessage(error, 'passkeys.addError'), 'error');
    } finally {
      this.busy.set(false);
    }
  }

  startRemove(id: number): void {
    this.removingId.set(id);
    this.removePassword = '';
  }

  cancelRemove(): void {
    this.removingId.set(null);
    this.removePassword = '';
  }

  async confirmRemove(id: number): Promise<void> {
    if (this.busy() || !this.removePassword) return;
    this.busy.set(true);
    try {
      await firstValueFrom(this.api.deletePasskey(id, this.removePassword));
      this.removingId.set(null);
      this.removePassword = '';
      this.toast.showToast(this.language.translate('passkeys.removed'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(this.requestErrorMessage(error, 'passkeys.removeError'), 'error');
    } finally {
      this.busy.set(false);
    }
  }

  private requestErrorMessage(error: unknown, fallbackKey: string): string {
    const status = getErrorStatus(error);
    const detail = getErrorDetail(error);
    if (status === 400 && detail?.includes('Invalid password')) {
      return this.language.translate('passkeys.invalidPassword');
    }
    if (status === 429) {
      return this.language.translate('passkeys.tooManyAttempts');
    }
    return getErrorMessage(error, this.language.translate(fallbackKey));
  }

  private webauthnErrorMessage(error: unknown, fallbackKey: string): string {
    const name = error instanceof Error ? error.name : '';
    if (name === 'NotAllowedError' || name === 'AbortError') {
      return this.language.translate('passkeys.cancelled');
    }
    if (name === 'InvalidStateError') {
      return this.language.translate('passkeys.alreadyRegistered');
    }
    return this.language.translate(fallbackKey);
  }
}
