import { ComponentFixture, TestBed } from '@angular/core/testing';
import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { provideRouter, Router } from '@angular/router';
import { LoginComponent } from './login.component';
import { AuthService } from '../../../core/services/auth.service';
import { WebAuthnService } from '../../../core/services/webauthn.service';

describe('LoginComponent', () => {
  let fixture: ComponentFixture<LoginComponent>;
  let component: LoginComponent;
  let router: Router;
  let auth: {
    isLoading: ReturnType<typeof signal<boolean>>;
    needsSetup: ReturnType<typeof vi.fn>;
    login: ReturnType<typeof vi.fn>;
    loginWithPasskey: ReturnType<typeof vi.fn>;
  };

  beforeEach(async () => {
    auth = {
      isLoading: signal(false),
      needsSetup: vi.fn().mockResolvedValue(false),
      login: vi.fn(),
      loginWithPasskey: vi.fn(),
    };

    await TestBed.configureTestingModule({
      imports: [LoginComponent],
      providers: [
        provideRouter([]),
        { provide: AuthService, useValue: auth },
        {
          provide: WebAuthnService,
          useValue: {
            isSupported: vi.fn(() => true),
            authenticate: vi.fn(),
            register: vi.fn(),
          },
        },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(LoginComponent);
    component = fixture.componentInstance;
    router = TestBed.inject(Router);
    await fixture.whenStable();
  });

  it('shows the backend detail for a blocked (403) login', async () => {
    auth.login.mockRejectedValue(
      new HttpErrorResponse({
        status: 403,
        error: { detail: 'This account has been disabled by an administrator' },
      })
    );
    component.username = 'blocked';
    component.password = 'Password123!';

    await component.handleSubmit();

    expect(component.error()).toBe('This account has been disabled by an administrator');
  });

  it('shows the rate-limit message on 429', async () => {
    auth.login.mockRejectedValue(new HttpErrorResponse({ status: 429 }));
    component.username = 'user';
    component.password = 'Password123!';

    await component.handleSubmit();

    expect(component.error()).toContain('Too many attempts');
  });

  it('shows a generic message on invalid credentials (401)', async () => {
    auth.login.mockRejectedValue(new HttpErrorResponse({ status: 401 }));
    component.username = 'user';
    component.password = 'wrong';

    await component.handleSubmit();

    expect(component.error()).toContain('Login failed');
  });

  it('offers the register link only during first-run setup', async () => {
    auth.needsSetup.mockResolvedValue(true);
    const fresh = TestBed.createComponent(LoginComponent);
    await fresh.whenStable();
    fresh.detectChanges();
    expect(fresh.componentInstance.showRegister()).toBe(true);
  });

  it('renders the passkey button only when WebAuthn is supported', () => {
    component.passkeySupported.set(false);
    fixture.detectChanges();
    expect(fixture.nativeElement.querySelector('[data-testid="passkey-login-button"]')).toBeNull();

    component.passkeySupported.set(true);
    fixture.detectChanges();
    expect(
      fixture.nativeElement.querySelector('[data-testid="passkey-login-button"]')
    ).not.toBeNull();
  });

  it('logs in with a passkey and navigates to the dashboard', async () => {
    auth.loginWithPasskey.mockResolvedValue(undefined);
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);

    await component.handlePasskeyLogin();

    expect(auth.loginWithPasskey).toHaveBeenCalled();
    expect(navigate).toHaveBeenCalledWith(['/']);
    expect(component.error()).toBe('');
  });

  it('starts the passkey login when the button is clicked', async () => {
    auth.loginWithPasskey.mockResolvedValue(undefined);
    component.passkeySupported.set(true);
    fixture.detectChanges();

    const button = fixture.nativeElement.querySelector(
      '[data-testid="passkey-login-button"]'
    ) as HTMLButtonElement;
    button.click();
    await fixture.whenStable();

    expect(auth.loginWithPasskey).toHaveBeenCalled();
  });

  it('shows a cancellation message when the passkey prompt is dismissed', async () => {
    const cancelled = new Error('user cancelled');
    cancelled.name = 'NotAllowedError';
    auth.loginWithPasskey.mockRejectedValue(cancelled);

    await component.handlePasskeyLogin();

    expect(component.error()).toBe('Passkey sign-in was cancelled.');
  });

  it('shows the backend reason for a disabled account (403) on passkey login', async () => {
    auth.loginWithPasskey.mockRejectedValue(
      new HttpErrorResponse({
        status: 403,
        error: { detail: 'This account has been disabled by an administrator' },
      })
    );

    await component.handlePasskeyLogin();

    expect(component.error()).toBe('This account has been disabled by an administrator');
  });

  it('shows a generic failure for an invalid passkey assertion (401)', async () => {
    auth.loginWithPasskey.mockRejectedValue(new HttpErrorResponse({ status: 401 }));

    await component.handlePasskeyLogin();

    expect(component.error()).toContain('Passkey sign-in failed');
  });
});
