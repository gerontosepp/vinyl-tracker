import { ComponentFixture, TestBed } from '@angular/core/testing';
import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { of, throwError } from 'rxjs';
import { PasskeySettingsComponent } from './passkey-settings.component';
import { ApiService } from '../../../../core/services/api.service';
import { LanguageService } from '../../../../core/services/language.service';
import { ToastService } from '../../../../core/services/toast.service';
import { WebAuthnService } from '../../../../core/services/webauthn.service';
import { PasskeyInfo } from '../../../../core/types';

const PASSKEY: PasskeyInfo = {
  id: 7,
  name: 'MacBook',
  createdAt: '2026-12-19T10:00:00Z',
  lastUsedAt: null,
};

describe('PasskeySettingsComponent', () => {
  let fixture: ComponentFixture<PasskeySettingsComponent>;
  let component: PasskeySettingsComponent;
  let api: {
    listPasskeys: ReturnType<typeof vi.fn>;
    startPasskeyRegistration: ReturnType<typeof vi.fn>;
    finishPasskeyRegistration: ReturnType<typeof vi.fn>;
    deletePasskey: ReturnType<typeof vi.fn>;
  };
  let toast: { showToast: ReturnType<typeof vi.fn> };
  let webAuthn: {
    isSupported: ReturnType<typeof vi.fn>;
    authenticate: ReturnType<typeof vi.fn>;
    register: ReturnType<typeof vi.fn>;
  };

  const createComponent = async (): Promise<void> => {
    fixture = TestBed.createComponent(PasskeySettingsComponent);
    component = fixture.componentInstance;
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
  };

  beforeEach(async () => {
    api = {
      listPasskeys: vi.fn(() => of([])),
      startPasskeyRegistration: vi.fn(() => of({ challengeId: 'c1', options: { challenge: 'abc' } })),
      finishPasskeyRegistration: vi.fn(() => of(PASSKEY)),
      deletePasskey: vi.fn(() => of(void 0)),
    };
    toast = { showToast: vi.fn() };
    webAuthn = {
      isSupported: vi.fn(() => true),
      authenticate: vi.fn(),
      register: vi.fn(),
    };

    await TestBed.configureTestingModule({
      imports: [PasskeySettingsComponent],
      providers: [
        { provide: ApiService, useValue: api },
        { provide: ToastService, useValue: toast },
        { provide: WebAuthnService, useValue: webAuthn },
        {
          provide: LanguageService,
          useValue: {
            language: signal('de'),
            translate: (key: string) => key,
          },
        },
      ],
    }).compileComponents();

    await createComponent();
  });

  it('loads and renders the registered passkeys', async () => {
    api.listPasskeys.mockReturnValue(of([PASSKEY]));
    await component.load();
    fixture.detectChanges();

    expect(component.passkeys()).toEqual([PASSKEY]);
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('MacBook');
    expect(text).toContain('passkeys.neverUsed');
  });

  it('shows the empty state when no passkeys exist', () => {
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('passkeys.empty');
  });

  it('adds a passkey after confirming the password', async () => {
    const credential = { id: 'cred-1', type: 'public-key' };
    webAuthn.register.mockResolvedValue(credential);
    api.listPasskeys.mockReturnValue(of([PASSKEY]));

    component.newName = 'MacBook';
    component.newPassword = 'Password123!';
    await component.add();

    expect(api.startPasskeyRegistration).toHaveBeenCalledWith('Password123!');
    expect(webAuthn.register).toHaveBeenCalledWith({ challenge: 'abc' });
    expect(api.finishPasskeyRegistration).toHaveBeenCalledWith('c1', 'MacBook', credential);
    expect(toast.showToast).toHaveBeenCalledWith('passkeys.added', 'success');
    expect(component.newName).toBe('');
    expect(component.newPassword).toBe('');
    expect(component.passkeys()).toEqual([PASSKEY]);
  });

  it('omits the name when the optional field is blank', async () => {
    webAuthn.register.mockResolvedValue({ id: 'cred-2' });

    component.newPassword = 'Password123!';
    await component.add();

    expect(api.finishPasskeyRegistration).toHaveBeenCalledWith('c1', undefined, { id: 'cred-2' });
  });

  it('does nothing without a password', async () => {
    await component.add();
    expect(api.startPasskeyRegistration).not.toHaveBeenCalled();
  });

  it('reports a cancelled WebAuthn prompt without calling finish', async () => {
    const cancelled = new Error('cancelled');
    cancelled.name = 'NotAllowedError';
    webAuthn.register.mockRejectedValue(cancelled);

    component.newPassword = 'Password123!';
    await component.add();

    expect(api.finishPasskeyRegistration).not.toHaveBeenCalled();
    expect(toast.showToast).toHaveBeenCalledWith('passkeys.cancelled', 'error');
  });

  it('maps a wrong re-auth password to a friendly message', async () => {
    api.startPasskeyRegistration.mockReturnValue(
      throwError(
        () =>
          new HttpErrorResponse({
            status: 400,
            error: { detail: 'Invalid password' },
          })
      )
    );

    component.newPassword = 'wrong';
    await component.add();

    expect(toast.showToast).toHaveBeenCalledWith('passkeys.invalidPassword', 'error');
  });

  it('removes a passkey only after password confirmation', async () => {
    api.listPasskeys.mockReturnValue(of([PASSKEY]));
    await component.load();

    component.startRemove(7);
    expect(component.removingId()).toBe(7);
    expect(api.deletePasskey).not.toHaveBeenCalled();

    component.removePassword = 'Password123!';
    api.listPasskeys.mockReturnValue(of([]));
    await component.confirmRemove(7);

    expect(api.deletePasskey).toHaveBeenCalledWith(7, 'Password123!');
    expect(toast.showToast).toHaveBeenCalledWith('passkeys.removed', 'success');
    expect(component.removingId()).toBeNull();
    expect(component.passkeys()).toEqual([]);
  });

  it('does not remove a passkey without a password', async () => {
    await component.confirmRemove(7);
    expect(api.deletePasskey).not.toHaveBeenCalled();
  });

  it('shows an error when removal fails', async () => {
    api.deletePasskey.mockReturnValue(
      throwError(() => new HttpErrorResponse({ status: 404, error: { detail: 'Not found' } }))
    );
    component.startRemove(7);
    component.removePassword = 'Password123!';

    await component.confirmRemove(7);

    expect(toast.showToast).toHaveBeenCalledWith(
      expect.any(String),
      'error'
    );
    expect(component.removingId()).toBe(7);
  });

  it('hides the enrollment form when WebAuthn is unsupported', async () => {
    webAuthn.isSupported.mockReturnValue(false);
    await createComponent();

    expect(component.passkeySupported()).toBe(false);
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('passkeys.unsupported');
    expect((fixture.nativeElement as HTMLElement).querySelector('form')).toBeNull();
  });

  it('opens and cancels the remove confirmation via the template', async () => {
    api.listPasskeys.mockReturnValue(of([PASSKEY]));
    await component.load();
    fixture.detectChanges();

    const el = fixture.nativeElement as HTMLElement;
    (el.querySelector('[data-testid="passkey-remove"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(component.removingId()).toBe(7);

    (el.querySelector('[data-testid="passkey-remove-cancel"]') as HTMLButtonElement).click();
    fixture.detectChanges();
    expect(component.removingId()).toBeNull();
  });

  it('submits the enrollment form with the name and password inputs', async () => {
    webAuthn.register.mockResolvedValue({ id: 'cred-3' });
    const el = fixture.nativeElement as HTMLElement;
    const nameInput = el.querySelector('input[name="newPasskeyName"]') as HTMLInputElement;
    const passwordInput = el.querySelector(
      'input[name="newPasskeyPassword"]'
    ) as HTMLInputElement;
    nameInput.value = 'iPhone';
    nameInput.dispatchEvent(new Event('input'));
    passwordInput.value = 'Password123!';
    passwordInput.dispatchEvent(new Event('input'));
    fixture.detectChanges();

    (el.querySelector('form') as HTMLFormElement).dispatchEvent(new Event('submit'));
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(api.startPasskeyRegistration).toHaveBeenCalledWith('Password123!');
    expect(api.finishPasskeyRegistration).toHaveBeenCalledWith('c1', 'iPhone', { id: 'cred-3' });
  });

  it('formats timestamps and maps unknown WebAuthn errors', async () => {
    expect(component.formatDate('2026-12-19T10:00:00Z')).toContain('2026');

    webAuthn.register.mockRejectedValue(new Error('unexpected'));
    component.newPassword = 'Password123!';
    await component.add();

    expect(toast.showToast).toHaveBeenCalledWith('passkeys.addError', 'error');
  });
});
