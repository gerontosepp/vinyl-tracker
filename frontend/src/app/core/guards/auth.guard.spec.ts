import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { EnvironmentInjector, runInInjectionContext, signal } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { authGuard } from './auth.guard';
import { AuthService } from '../services/auth.service';

describe('authGuard', () => {
  let injector: EnvironmentInjector;
  let router: Router;
  let authService: { user: ReturnType<typeof signal<unknown | null>>; isCheckingSession: ReturnType<typeof signal<boolean>> };

  beforeEach(async () => {
    authService = {
      user: signal(null),
      isCheckingSession: signal(false),
    };

    await TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        { provide: AuthService, useValue: authService },
      ],
    }).compileComponents();

    injector = TestBed.inject(EnvironmentInjector);
    router = TestBed.inject(Router);
  });

  const callGuard = (): unknown => runInInjectionContext(injector, () => authGuard(undefined as never, {} as never));
  const guardValue = async (): Promise<unknown> => firstValueFrom(callGuard() as Parameters<typeof firstValueFrom>[0]);

  it('allows a signed-in user through without checking the session', () => {
    authService.user.set({ id: 1, username: 'testuser' });
    expect(callGuard()).toBe(true);
  });

  it('redirects a signed-out user to the login page', async () => {
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    expect(callGuard()).toBe(false);
    expect(navigate).toHaveBeenCalledWith(['/login']);
  });

  it('waits for the start-up session check before deciding', async () => {
    authService.isCheckingSession.set(true);
    const pending = guardValue();

    authService.user.set({ id: 1, username: 'testuser' });
    authService.isCheckingSession.set(false);
    await expect(pending).resolves.toBe(true);
  });

  it('redirects to login once the session check found no user', async () => {
    const navigate = vi.spyOn(router, 'navigate').mockResolvedValue(true);
    authService.isCheckingSession.set(true);
    const pending = guardValue();

    authService.isCheckingSession.set(false);
    await expect(pending).resolves.toBe(false);
    expect(navigate).toHaveBeenCalledWith(['/login']);
  });
});
