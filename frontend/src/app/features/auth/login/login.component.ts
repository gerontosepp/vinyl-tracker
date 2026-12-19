import { Component, inject, signal, ChangeDetectionStrategy } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { FormsModule } from '@angular/forms';
import { AuthService } from '../../../core/services/auth.service';
import { APP_VERSION } from '../../../core/constants/release-info.data';
import { getErrorDetail, getErrorStatus } from '../../../core/utils/error';
import { WebAuthnService } from '../../../core/services/webauthn.service';

@Component({
  selector: 'app-login',
  standalone: true,
  imports: [FormsModule, RouterLink],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="flex flex-col items-center justify-center min-h-screen bg-gray-100 dark:bg-gray-900 p-4 transition-colors"
    >
      <div
        class="bg-white dark:bg-gray-800 p-6 rounded-xl shadow-md w-full max-w-sm transition-colors"
      >
        <div class="flex flex-col items-center justify-center gap-3 mb-6">
          <img
            src="/favicon.svg"
            alt="Vinyl Tracker Logo"
            class="w-20 h-20 rounded-full shadow-lg"
          />
          <div class="flex items-center justify-center gap-2">
            <h1 class="text-2xl font-bold text-center text-gray-900 dark:text-gray-100">
              Vinyl Tracker
            </h1>
            <span
              class="text-xs text-gray-500 dark:text-gray-400 bg-gray-100 dark:bg-gray-700 px-2 py-0.5 rounded-full"
            >
              v{{ appVersion }}
            </span>
          </div>
        </div>

        @if (error()) {
          <div
            class="bg-red-100 dark:bg-red-900/40 text-red-700 dark:text-red-300 p-2 mb-4 rounded text-sm text-center"
          >
            {{ error() }}
          </div>
        }

        <form (ngSubmit)="handleSubmit()" #loginForm="ngForm" class="space-y-4">
          <div>
            <label for="login-username" class="block text-sm font-medium text-gray-700 dark:text-gray-300">
              Username
            </label>
            <input
              id="login-username"
              type="text"
              name="username"
              [(ngModel)]="username"
              required
              class="mt-1 block w-full border border-gray-300 dark:border-gray-600 rounded p-2 bg-white dark:bg-gray-700 text-gray-900 dark:text-gray-100"
              placeholder="Enter your username"
            />
          </div>
          <div>
            <label for="login-password" class="block text-sm font-medium text-gray-700 dark:text-gray-300">
              Password
            </label>
            <input
              id="login-password"
              type="password"
              name="password"
              [(ngModel)]="password"
              required
              class="mt-1 block w-full border border-gray-300 dark:border-gray-600 rounded p-2 bg-white dark:bg-gray-700 text-gray-900 dark:text-gray-100"
              placeholder="Enter your password"
            />
          </div>

          <button
            type="submit"
            [disabled]="authService.isLoading() || !loginForm.valid"
            class="w-full bg-indigo-600 text-white p-2 rounded hover:bg-indigo-700 disabled:bg-indigo-300 cursor-pointer"
          >
            {{ authService.isLoading() ? 'Logging in...' : 'Login' }}
          </button>
        </form>

        @if (passkeySupported()) {
          <div class="my-4 flex items-center gap-3">
            <div class="h-px flex-1 bg-gray-200 dark:bg-gray-700"></div>
            <span class="text-xs text-gray-500 dark:text-gray-400">or</span>
            <div class="h-px flex-1 bg-gray-200 dark:bg-gray-700"></div>
          </div>
          <button
            type="button"
            (click)="handlePasskeyLogin()"
            [disabled]="authService.isLoading()"
            data-testid="passkey-login-button"
            class="w-full bg-gray-900 dark:bg-gray-700 text-white p-2 rounded hover:bg-gray-800 dark:hover:bg-gray-600 disabled:opacity-50 cursor-pointer"
          >
            {{ authService.isLoading() ? 'Waiting for passkey...' : 'Sign in with passkey' }}
          </button>
        }

        <div class="mt-4 text-center text-sm flex justify-between">
          <a routerLink="/forgot-password" class="text-indigo-600 dark:text-indigo-400 hover:underline">
            Forgot Password?
          </a>
          @if (showRegister()) {
            <a routerLink="/register" class="text-indigo-600 dark:text-indigo-400 hover:underline">
              Register here
            </a>
          }
        </div>
      </div>
    </div>
  `,
})
export class LoginComponent {
  readonly authService = inject(AuthService);
  readonly appVersion = APP_VERSION;
  private readonly router = inject(Router);
  private readonly webAuthn = inject(WebAuthnService);

  username = '';
  password = '';
  readonly error = signal<string>('');
  /** Register link is only offered during first-run setup (no users yet). */
  readonly showRegister = signal<boolean>(false);
  /** Hidden when the browser has no WebAuthn support. */
  readonly passkeySupported = signal<boolean>(this.webAuthn.isSupported());

  constructor() {
    this.authService
      .needsSetup()
      .then((needsSetup) => this.showRegister.set(needsSetup))
      .catch(() => this.showRegister.set(false));
  }

  async handleSubmit(): Promise<void> {
    if (!this.username.trim()) return;
    this.error.set('');

    try {
      await this.authService.login(this.username, this.password);
      this.router.navigate(['/']);
    } catch (err) {
      const status = getErrorStatus(err);
      if (status === 429) {
        this.error.set('Too many attempts. Please wait a minute and try again.');
      } else if (status === 403) {
        // e.g. a blocked account: surface the backend's reason instead of a generic message.
        this.error.set(
          getErrorDetail(err) ?? 'Login failed. Please check your username/password.'
        );
      } else {
        this.error.set('Login failed. Please check your username/password.');
      }
    }
  }

  async handlePasskeyLogin(): Promise<void> {
    if (this.authService.isLoading()) return;
    this.error.set('');
    try {
      await this.authService.loginWithPasskey();
      this.router.navigate(['/']);
    } catch (err) {
      this.error.set(this.passkeyErrorMessage(err));
    }
  }

  private passkeyErrorMessage(err: unknown): string {
    const name = err instanceof Error ? err.name : '';
    if (name === 'NotAllowedError' || name === 'AbortError') {
      return 'Passkey sign-in was cancelled.';
    }
    const status = getErrorStatus(err);
    if (status === 429) {
      return 'Too many attempts. Please wait a minute and try again.';
    }
    if (status === 403) {
      return getErrorDetail(err) ?? 'Login failed. Please check your username/password.';
    }
    if (status === 401) {
      return 'Passkey sign-in failed. Please try again or use your password.';
    }
    return getErrorDetail(err) ?? 'Passkey sign-in failed.';
  }
}
