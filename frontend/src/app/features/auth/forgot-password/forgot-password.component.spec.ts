import type { MockedObject } from "vitest";
import { ComponentFixture, TestBed } from '@angular/core/testing';
import { ForgotPasswordComponent } from './forgot-password.component';
import { ApiService } from '../../../core/services/api.service';
import { ToastService } from '../../../core/services/toast.service';
import { Router, provideRouter } from '@angular/router';
import { of, throwError } from 'rxjs';

describe('ForgotPasswordComponent', () => {
  let component: ForgotPasswordComponent;
  let fixture: ComponentFixture<ForgotPasswordComponent>;
  let apiService: MockedObject<ApiService>;
  let toastService: MockedObject<ToastService>;
  let router: Router;

  beforeEach(async () => {
    const apiSpy = {
      resetPassword: vi.fn().mockName("ApiService.resetPassword")
    };
    const toastSpy = {
      showToast: vi.fn().mockName("ToastService.showToast")
    };

    await TestBed.configureTestingModule({
      imports: [ForgotPasswordComponent],
      providers: [
        provideRouter([]),
        { provide: ApiService, useValue: apiSpy },
        { provide: ToastService, useValue: toastSpy },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(ForgotPasswordComponent);
    component = fixture.componentInstance;
    apiService = TestBed.inject(ApiService) as MockedObject<ApiService>;
    toastService = TestBed.inject(ToastService) as MockedObject<ToastService>;
    router = TestBed.inject(Router);
    vi.spyOn(router, 'navigate').mockResolvedValue(true);
    fixture.detectChanges();
  });

  it('should create', () => {
    expect(component).toBeTruthy();
  });

  it('should reject passwords shorter than 8 characters', async () => {
    component.username = 'testuser';
    component.newPassword = 'short';
    component.confirmPassword = 'short';
    component.discogsToken = 'token123';

    await component.handleSubmit();

    expect(component.error()).toBe('New password must be at least 8 characters long');
    expect(apiService.resetPassword).not.toHaveBeenCalled();
  });

  it('should reject mismatched passwords', async () => {
    component.username = 'testuser';
    component.newPassword = 'password123';
    component.confirmPassword = 'password456';
    component.discogsToken = 'token123';

    await component.handleSubmit();

    expect(component.error()).toBe('Passwords do not match');
    expect(apiService.resetPassword).not.toHaveBeenCalled();
  });

  it('should call apiService and navigate to /login on success', async () => {
    component.username = 'testuser';
    component.newPassword = 'validPassword123!';
    component.confirmPassword = 'validPassword123!';
    component.discogsToken = 'my_discogs_token_123';

    apiService.resetPassword.mockReturnValue(of({ id: 1, username: 'testuser' }));

    await component.handleSubmit();

    expect(apiService.resetPassword).toHaveBeenCalledWith('testuser', 'validPassword123!', 'my_discogs_token_123');
    expect(toastService.showToast).toHaveBeenCalledWith('Password reset successfully. Please sign in.', 'success');
    expect(router.navigate).toHaveBeenCalledWith(['/login']);
    expect(component.error()).toBe('');
  });

  it('should display error message on API failure', async () => {
    component.username = 'testuser';
    component.newPassword = 'validPassword123!';
    component.confirmPassword = 'validPassword123!';
    component.discogsToken = 'wrong_token';

    apiService.resetPassword.mockReturnValue(throwError(() => ({
      status: 401,
      error: { detail: 'Invalid verification credentials for password reset.' },
    })));

    await component.handleSubmit();

    expect(component.error()).toBe('Invalid verification credentials for password reset.');
    expect(router.navigate).not.toHaveBeenCalled();
  });

  it('submits the form and updates the fields via the DOM', async () => {
    apiService.resetPassword.mockReturnValue(of({ id: 1, username: 'testuser' }));

    const username = fixture.nativeElement.querySelector('input[name="username"]') as HTMLInputElement;
    const newPassword = fixture.nativeElement.querySelector('input[name="newPassword"]') as HTMLInputElement;
    const confirmPassword = fixture.nativeElement.querySelector('input[name="confirmPassword"]') as HTMLInputElement;
    const discogsToken = fixture.nativeElement.querySelector('input[name="discogsToken"]') as HTMLInputElement;

    username.value = 'testuser';
    username.dispatchEvent(new Event('input'));
    newPassword.value = 'validPassword123!';
    newPassword.dispatchEvent(new Event('input'));
    confirmPassword.value = 'validPassword123!';
    confirmPassword.dispatchEvent(new Event('input'));
    discogsToken.value = 'my_discogs_token_123';
    discogsToken.dispatchEvent(new Event('input'));

    expect(component.username).toBe('testuser');
    expect(component.newPassword).toBe('validPassword123!');
    expect(component.confirmPassword).toBe('validPassword123!');
    expect(component.discogsToken).toBe('my_discogs_token_123');

    const form = fixture.nativeElement.querySelector('form') as HTMLFormElement;
    form.dispatchEvent(new Event('submit'));

    await new Promise((r) => setTimeout(r, 0));
    expect(apiService.resetPassword).toHaveBeenCalledWith('testuser', 'validPassword123!', 'my_discogs_token_123');
    expect(router.navigate).toHaveBeenCalledWith(['/login']);
  });

  it('shows the rate-limit message for a 429 response', async () => {
    apiService.resetPassword.mockReturnValue(throwError(() => ({ status: 429 })));
    component.username = 'testuser';
    component.newPassword = 'validPassword123!';
    component.confirmPassword = 'validPassword123!';
    component.discogsToken = 'token';

    await component.handleSubmit();

    expect(component.error()).toBe('Too many attempts. Please wait a minute and try again.');
  });

  it('shows a generic error without a detail', async () => {
    apiService.resetPassword.mockReturnValue(throwError(() => new Error('network down')));
    component.username = 'testuser';
    component.newPassword = 'validPassword123!';
    component.confirmPassword = 'validPassword123!';
    component.discogsToken = 'token';

    await component.handleSubmit();

    expect(component.error()).toBe('Failed to reset password. Verify username and Discogs token.');
  });
});
