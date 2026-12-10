import { ComponentFixture, TestBed } from '@angular/core/testing';
import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { provideRouter } from '@angular/router';
import { LoginComponent } from './login.component';
import { AuthService } from '../../../core/services/auth.service';

describe('LoginComponent', () => {
  let fixture: ComponentFixture<LoginComponent>;
  let component: LoginComponent;
  let auth: {
    isLoading: ReturnType<typeof signal<boolean>>;
    needsSetup: ReturnType<typeof vi.fn>;
    login: ReturnType<typeof vi.fn>;
  };

  beforeEach(async () => {
    auth = {
      isLoading: signal(false),
      needsSetup: vi.fn().mockResolvedValue(false),
      login: vi.fn(),
    };

    await TestBed.configureTestingModule({
      imports: [LoginComponent],
      providers: [provideRouter([]), { provide: AuthService, useValue: auth }],
    }).compileComponents();

    fixture = TestBed.createComponent(LoginComponent);
    component = fixture.componentInstance;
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
});
