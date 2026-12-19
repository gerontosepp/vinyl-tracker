import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { firstValueFrom } from 'rxjs';
import { LucidePlus, LucideTrash2 } from '@lucide/angular';
import { ApiService } from '../../../../core/services/api.service';
import { AuthService } from '../../../../core/services/auth.service';
import { LanguageService } from '../../../../core/services/language.service';
import { ToastService } from '../../../../core/services/toast.service';
import { TranslatePipe } from '../../../../core/pipes/translate.pipe';
import { UserAdmin } from '../../../../core/types';
import { getErrorMessage } from '../../../../core/utils/error';

/**
 * Admin-only user management card inside the settings. Visibility is gated by the
 * settings component (only rendered for administrators); the backend enforces the
 * same rule independently.
 */
@Component({
  selector: 'app-user-management',
  standalone: true,
  imports: [FormsModule, TranslatePipe, LucidePlus, LucideTrash2],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="bg-white dark:bg-slate-800 rounded-2xl shadow-sm border border-slate-200/50 dark:border-slate-600 p-6 transition-colors"
    >
      <div class="flex items-start justify-between gap-4 mb-4">
        <div>
          <h3 class="text-lg font-bold text-slate-900 dark:text-slate-100 mb-2">
            {{ 'settings.usersTitle' | translate }}
          </h3>
          <p class="text-sm text-slate-500 dark:text-slate-400 font-medium">
            {{ 'settings.usersDesc' | translate }}
          </p>
        </div>
        <button
          type="button"
          (click)="toggleCreate()"
          class="shrink-0 bg-indigo-50 dark:bg-indigo-900/20 text-indigo-700 dark:text-indigo-400 border border-indigo-200 dark:border-indigo-800/50 font-bold px-3 py-2 rounded-xl hover:bg-indigo-100 dark:hover:bg-indigo-900/40 transition-colors flex items-center gap-2 cursor-pointer"
        >
          <svg lucidePlus [size]="16"></svg>
          {{ 'settings.usersAdd' | translate }}
        </button>
      </div>

      @if (showCreate()) {
        <form
          (ngSubmit)="create()"
          class="mb-5 p-4 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-3"
        >
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <input
              type="text"
              name="newUsername"
              [(ngModel)]="newUsername"
              required
              [placeholder]="'settings.usersUsername' | translate"
              class="border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
            />
            <input
              type="password"
              name="newPassword"
              [(ngModel)]="newPassword"
              required
              [placeholder]="'settings.usersPassword' | translate"
              class="border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
            />
          </div>
          <label class="flex items-center gap-2 text-sm text-slate-700 dark:text-slate-300">
            <input type="checkbox" name="newIsAdmin" [(ngModel)]="newIsAdmin" class="rounded" />
            {{ 'settings.usersIsAdmin' | translate }}
          </label>
          <p class="text-xs text-slate-400">{{ 'settings.usersMinLength' | translate }}</p>
          <div class="flex gap-2">
            <button
              type="submit"
              class="bg-indigo-600 text-white font-bold px-4 py-2 rounded-lg hover:bg-indigo-700 cursor-pointer"
            >
              {{ 'settings.usersCreate' | translate }}
            </button>
            <button
              type="button"
              (click)="showCreate.set(false)"
              class="px-4 py-2 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
            >
              {{ 'settings.usersCancel' | translate }}
            </button>
          </div>
        </form>
      }

      @if (loading()) {
        <p class="text-sm text-slate-400">…</p>
      } @else if (users().length === 0) {
        <p class="text-sm text-slate-400">{{ 'settings.usersNoUsers' | translate }}</p>
      } @else {
        <ul class="divide-y divide-slate-200 dark:divide-slate-700">
          @for (u of users(); track u.id) {
            <li class="py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div class="flex items-center gap-2 flex-wrap">
                <span class="font-semibold text-slate-900 dark:text-slate-100">{{ u.username }}</span>
                @if (u.isAdmin) {
                  <span
                    class="text-xs bg-violet-100 dark:bg-violet-900/30 text-violet-700 dark:text-violet-300 px-2 py-0.5 rounded-full"
                    >{{ 'settings.usersAdminBadge' | translate }}</span
                  >
                } @else {
                  <span
                    class="text-xs bg-slate-100 dark:bg-slate-700 text-slate-600 dark:text-slate-300 px-2 py-0.5 rounded-full"
                    >{{ 'settings.usersUserBadge' | translate }}</span
                  >
                }
                @if (u.isActive) {
                  <span
                    class="text-xs bg-emerald-100 dark:bg-emerald-900/30 text-emerald-700 dark:text-emerald-300 px-2 py-0.5 rounded-full"
                    >{{ 'settings.usersActive' | translate }}</span
                  >
                } @else {
                  <span
                    class="text-xs bg-red-100 dark:bg-red-900/30 text-red-700 dark:text-red-300 px-2 py-0.5 rounded-full"
                    >{{ 'settings.usersBlocked' | translate }}</span
                  >
                }
                @if (isSelf(u)) {
                  <span class="text-xs text-slate-400">({{ 'settings.usersYou' | translate }})</span>
                }
              </div>

              <div class="flex flex-wrap gap-2">
                @if (!isSelf(u)) {
                  <button
                    type="button"
                    (click)="toggleRole(u)"
                    class="text-xs px-2 py-1 rounded-lg border border-slate-300 dark:border-slate-600 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 cursor-pointer"
                  >
                    {{ u.isAdmin ? ('settings.usersRevokeAdmin' | translate) : ('settings.usersMakeAdmin' | translate) }}
                  </button>
                  <button
                    type="button"
                    (click)="toggleActive(u)"
                    class="text-xs px-2 py-1 rounded-lg border border-amber-300 dark:border-amber-700 text-amber-700 dark:text-amber-400 hover:bg-amber-50 dark:hover:bg-amber-900/20 cursor-pointer"
                  >
                    {{ u.isActive ? ('settings.usersBlock' | translate) : ('settings.usersUnblock' | translate) }}
                  </button>
                  <button
                    type="button"
                    (click)="openDelete(u)"
                    class="text-xs px-2 py-1 rounded-lg border border-red-300 dark:border-red-800 text-red-700 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20 flex items-center gap-1 cursor-pointer"
                  >
                    <svg lucideTrash2 [size]="12"></svg>
                    {{ 'settings.usersDelete' | translate }}
                  </button>
                  <button
                    type="button"
                    (click)="openEdit(u)"
                    class="text-xs px-2 py-1 rounded-lg border border-slate-300 dark:border-slate-600 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 cursor-pointer"
                  >
                    {{ 'settings.usersEdit' | translate }}
                  </button>
                  <button
                    type="button"
                    (click)="resetPasskeys(u)"
                    data-testid="reset-passkeys"
                    class="text-xs px-2 py-1 rounded-lg border border-amber-300 dark:border-amber-700 text-amber-700 dark:text-amber-400 hover:bg-amber-50 dark:hover:bg-amber-900/20 cursor-pointer"
                  >
                    {{ 'settings.usersResetPasskeys' | translate }}
                  </button>
                }
                <button
                  type="button"
                  (click)="openReset(u)"
                  class="text-xs px-2 py-1 rounded-lg border border-slate-300 dark:border-slate-600 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 cursor-pointer"
                >
                  {{ 'settings.usersReset' | translate }}
                </button>
              </div>
            </li>
          }
        </ul>
      }

      @if (pendingEdit(); as u) {
        <div class="mt-4 p-4 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-2">
          <p class="text-sm font-semibold text-slate-700 dark:text-slate-300">
            {{ 'settings.usersEdit' | translate }}: {{ u.username }}
          </p>
          <input
            type="text"
            [(ngModel)]="editUsername"
            class="w-full border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
          />
          <div class="flex gap-2">
            <button type="button" (click)="saveUsername()" class="bg-indigo-600 text-white text-sm font-bold px-3 py-1.5 rounded-lg hover:bg-indigo-700 cursor-pointer">
              {{ 'settings.usersSave' | translate }}
            </button>
            <button type="button" (click)="pendingEdit.set(null)" class="text-sm px-3 py-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer">
              {{ 'settings.usersCancel' | translate }}
            </button>
          </div>
        </div>
      }

      @if (pendingReset(); as u) {
        <div class="mt-4 p-4 rounded-xl bg-slate-50 dark:bg-slate-900/40 border border-slate-200 dark:border-slate-700 space-y-2">
          <p class="text-sm font-semibold text-slate-700 dark:text-slate-300">
            {{ 'settings.usersReset' | translate }}: {{ u.username }}
          </p>
          <input
            type="password"
            [(ngModel)]="resetPassword"
            [placeholder]="'settings.usersNewPassword' | translate"
            class="w-full border border-slate-300 dark:border-slate-600 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
          />
          <div class="flex gap-2">
            <button type="button" (click)="savePassword()" class="bg-indigo-600 text-white text-sm font-bold px-3 py-1.5 rounded-lg hover:bg-indigo-700 cursor-pointer">
              {{ 'settings.usersSave' | translate }}
            </button>
            <button type="button" (click)="pendingReset.set(null)" class="text-sm px-3 py-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer">
              {{ 'settings.usersCancel' | translate }}
            </button>
          </div>
        </div>
      }

      @if (pendingDelete(); as u) {
        <div class="mt-4 p-4 rounded-xl bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800/50 space-y-2">
          <p class="text-sm font-semibold text-red-700 dark:text-red-300">
            {{ 'settings.usersDelete' | translate }}: {{ u.username }}
          </p>
          <p class="text-xs text-red-600 dark:text-red-400">{{ 'settings.usersDeleteHint' | translate }}</p>
          <input
            type="text"
            [(ngModel)]="deleteConfirm"
            [placeholder]="u.username"
            class="w-full border border-red-300 dark:border-red-700 rounded-lg p-2 bg-white dark:bg-slate-700 text-slate-900 dark:text-slate-100"
          />
          <div class="flex gap-2">
            <button
              type="button"
              (click)="confirmDelete()"
              [disabled]="deleteConfirm.trim() !== u.username"
              class="bg-red-600 text-white text-sm font-bold px-3 py-1.5 rounded-lg hover:bg-red-700 disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
            >
              {{ 'settings.usersDelete' | translate }}
            </button>
            <button type="button" (click)="pendingDelete.set(null)" class="text-sm px-3 py-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer">
              {{ 'settings.usersCancel' | translate }}
            </button>
          </div>
        </div>
      }
    </div>
  `,
})
export class UserManagementComponent {
  private readonly api = inject(ApiService);
  private readonly toast = inject(ToastService);
  private readonly auth = inject(AuthService);
  private readonly language = inject(LanguageService);

  readonly users = signal<UserAdmin[]>([]);
  readonly loading = signal<boolean>(true);
  readonly showCreate = signal<boolean>(false);
  readonly pendingEdit = signal<UserAdmin | null>(null);
  readonly pendingReset = signal<UserAdmin | null>(null);
  readonly pendingDelete = signal<UserAdmin | null>(null);

  private readonly currentUserId = computed<number>(() => this.auth.user()?.id ?? -1);

  newUsername = '';
  newPassword = '';
  newIsAdmin = false;
  editUsername = '';
  resetPassword = '';
  deleteConfirm = '';

  constructor() {
    void this.load();
  }

  isSelf(user: UserAdmin): boolean {
    return user.id === this.currentUserId();
  }

  toggleCreate(): void {
    this.showCreate.update((v) => !v);
  }

  async load(): Promise<void> {
    this.loading.set(true);
    try {
      this.users.set(await firstValueFrom(this.api.listUsers()));
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to load users.'), 'error');
    } finally {
      this.loading.set(false);
    }
  }

  async create(): Promise<void> {
    const username = this.newUsername.trim();
    if (username.length < 3 || this.newPassword.length < 8) {
      this.toast.showToast(this.language.translate('settings.usersMinLength'), 'error');
      return;
    }
    try {
      await firstValueFrom(this.api.createUser(username, this.newPassword, this.newIsAdmin));
      this.newUsername = '';
      this.newPassword = '';
      this.newIsAdmin = false;
      this.showCreate.set(false);
      this.toast.showToast(this.language.translate('settings.usersCreated'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to create user.'), 'error');
    }
  }

  async toggleRole(user: UserAdmin): Promise<void> {
    try {
      await firstValueFrom(this.api.updateUser(user.id, { isAdmin: !user.isAdmin }));
      this.toast.showToast(this.language.translate('settings.usersUpdated'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to update user.'), 'error');
    }
  }

  async toggleActive(user: UserAdmin): Promise<void> {
    try {
      if (user.isActive) {
        await firstValueFrom(this.api.blockUser(user.id));
        this.toast.showToast(this.language.translate('settings.usersBlockedMsg'), 'success');
      } else {
        await firstValueFrom(this.api.unblockUser(user.id));
        this.toast.showToast(this.language.translate('settings.usersUnblockedMsg'), 'success');
      }
      await this.load();
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to change user status.'), 'error');
    }
  }

  openEdit(user: UserAdmin): void {
    this.editUsername = user.username;
    this.pendingEdit.set(user);
  }

  async saveUsername(): Promise<void> {
    const user = this.pendingEdit();
    if (!user) return;
    try {
      await firstValueFrom(this.api.updateUser(user.id, { username: this.editUsername.trim() }));
      this.pendingEdit.set(null);
      this.toast.showToast(this.language.translate('settings.usersUpdated'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to rename user.'), 'error');
    }
  }

  openReset(user: UserAdmin): void {
    this.resetPassword = '';
    this.pendingReset.set(user);
  }

  async savePassword(): Promise<void> {
    const user = this.pendingReset();
    if (!user) return;
    if (this.resetPassword.length < 8) {
      this.toast.showToast(this.language.translate('settings.usersMinLength'), 'error');
      return;
    }
    try {
      await firstValueFrom(this.api.resetUserPassword(user.id, this.resetPassword));
      this.pendingReset.set(null);
      this.toast.showToast(this.language.translate('settings.usersPasswordSet'), 'success');
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to reset password.'), 'error');
    }
  }

  async resetPasskeys(user: UserAdmin): Promise<void> {
    try {
      const result = await firstValueFrom(this.api.resetUserPasskeys(user.id));
      if (result.removed > 0) {
        this.toast.showToast(
          this.language.translate('passkeys.adminResetMsg', { count: result.removed }),
          'success'
        );
      } else {
        this.toast.showToast(this.language.translate('passkeys.adminResetNone'), 'success');
      }
    } catch (error) {
      this.toast.showToast(
        getErrorMessage(error, this.language.translate('passkeys.adminResetError')),
        'error'
      );
    }
  }

  openDelete(user: UserAdmin): void {
    this.deleteConfirm = '';
    this.pendingDelete.set(user);
  }

  async confirmDelete(): Promise<void> {
    const user = this.pendingDelete();
    if (!user) return;
    try {
      await firstValueFrom(this.api.deleteUser(user.id, this.deleteConfirm.trim()));
      this.pendingDelete.set(null);
      this.toast.showToast(this.language.translate('settings.usersDeleted'), 'success');
      await this.load();
    } catch (error) {
      this.toast.showToast(getErrorMessage(error, 'Failed to delete user.'), 'error');
    }
  }
}
