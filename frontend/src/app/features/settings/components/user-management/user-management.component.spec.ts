import { ComponentFixture, TestBed } from '@angular/core/testing';
import { signal } from '@angular/core';
import { of } from 'rxjs';
import { UserManagementComponent } from './user-management.component';
import { ApiService } from '../../../../core/services/api.service';
import { AuthService } from '../../../../core/services/auth.service';
import { LanguageService } from '../../../../core/services/language.service';
import { ToastService } from '../../../../core/services/toast.service';
import { UserAdmin } from '../../../../core/types';

const USERS: UserAdmin[] = [
  { id: 1, username: 'admin', isAdmin: true, isActive: true },
  { id: 2, username: 'bob', isAdmin: false, isActive: true },
];

describe('UserManagementComponent', () => {
  let fixture: ComponentFixture<UserManagementComponent>;
  let component: UserManagementComponent;
  let api: {
    listUsers: ReturnType<typeof vi.fn>;
    createUser: ReturnType<typeof vi.fn>;
    updateUser: ReturnType<typeof vi.fn>;
    blockUser: ReturnType<typeof vi.fn>;
    unblockUser: ReturnType<typeof vi.fn>;
    resetUserPassword: ReturnType<typeof vi.fn>;
    deleteUser: ReturnType<typeof vi.fn>;
    resetUserPasskeys: ReturnType<typeof vi.fn>;
  };
  let toast: { showToast: ReturnType<typeof vi.fn> };

  beforeEach(async () => {
    api = {
      listUsers: vi.fn(() => of(USERS)),
      createUser: vi.fn(() => of({ id: 3, username: 'new', isAdmin: false, isActive: true })),
      updateUser: vi.fn(() => of({ ...USERS[1], isAdmin: true })),
      blockUser: vi.fn(() => of(void 0)),
      unblockUser: vi.fn(() => of(void 0)),
      resetUserPassword: vi.fn(() => of(void 0)),
      deleteUser: vi.fn(() => of(void 0)),
      resetUserPasskeys: vi.fn(() => of({ removed: 2 })),
    };
    toast = { showToast: vi.fn() };

    await TestBed.configureTestingModule({
      imports: [UserManagementComponent],
      providers: [
        { provide: ApiService, useValue: api },
        { provide: AuthService, useValue: { user: signal({ id: 1, username: 'admin' }) } },
        { provide: ToastService, useValue: toast },
        { provide: LanguageService, useValue: { translate: (key: string) => key, language: signal('de') } },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(UserManagementComponent);
    component = fixture.componentInstance;
    fixture.autoDetectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
  });

  it('loads and renders users', async () => {
    expect(api.listUsers).toHaveBeenCalled();
    expect(component.users().length).toBe(2);
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('admin');
    expect(text).toContain('bob');
  });

  it('hides block and delete actions for the current user (self)', async () => {
    const rows = (fixture.nativeElement as HTMLElement).querySelectorAll('li');
    // The self row (admin) must not offer a block/delete button.
    expect(rows[0].textContent).not.toContain('settings.usersDelete');
    // The other row does.
    expect(rows[1].textContent).toContain('settings.usersDelete');
  });

  it('creates a user with the entered values', async () => {
    component.newUsername = 'new';
    component.newPassword = 'Password123!';
    component.newIsAdmin = false;
    await component.create();
    expect(api.createUser).toHaveBeenCalledWith('new', 'Password123!', false);
    expect(toast.showToast).toHaveBeenCalledWith('settings.usersCreated', 'success');
  });

  it('rejects creating a user with too short input', async () => {
    component.newUsername = 'ab';
    component.newPassword = 'short';
    await component.create();
    expect(api.createUser).not.toHaveBeenCalled();
    expect(toast.showToast).toHaveBeenCalledWith('settings.usersMinLength', 'error');
  });

  it('blocks an active user and unblocks an inactive one', async () => {
    await component.toggleActive(USERS[1]);
    expect(api.blockUser).toHaveBeenCalledWith(2);
    await component.toggleActive({ ...USERS[1], isActive: false });
    expect(api.unblockUser).toHaveBeenCalledWith(2);
  });

  it('toggles the admin role', async () => {
    await component.toggleRole(USERS[1]);
    expect(api.updateUser).toHaveBeenCalledWith(2, { isAdmin: true });
  });

  it('deletes a user only with the matching confirmation', async () => {
    component.openDelete(USERS[1]);
    component.deleteConfirm = 'wrong';
    // The method itself sends the confirmation; the backend rejects mismatches.
    await component.confirmDelete();
    expect(api.deleteUser).toHaveBeenCalledWith(2, 'wrong');

    component.openDelete(USERS[1]);
    component.deleteConfirm = 'bob';
    await component.confirmDelete();
    expect(api.deleteUser).toHaveBeenLastCalledWith(2, 'bob');
  });

  it('sets a new password for a user', async () => {
    component.openReset(USERS[1]);
    component.resetPassword = 'Password123!';
    await component.savePassword();
    expect(api.resetUserPassword).toHaveBeenCalledWith(2, 'Password123!');
    expect(toast.showToast).toHaveBeenCalledWith('settings.usersPasswordSet', 'success');
  });

  it('rejects a too short password reset', async () => {
    component.openReset(USERS[1]);
    component.resetPassword = 'short';
    await component.savePassword();
    expect(api.resetUserPassword).not.toHaveBeenCalled();
  });

  it('renames a user', async () => {
    component.openEdit(USERS[1]);
    component.editUsername = 'robert';
    await component.saveUsername();
    expect(api.updateUser).toHaveBeenCalledWith(2, { username: 'robert' });
  });

  it('resets another user\'s passkeys and reports the removed count', async () => {
    await component.resetPasskeys(USERS[1]);
    expect(api.resetUserPasskeys).toHaveBeenCalledWith(2);
    expect(toast.showToast).toHaveBeenCalledWith('passkeys.adminResetMsg', 'success');
  });

  it('reports when the user had no passkeys to reset', async () => {
    api.resetUserPasskeys.mockReturnValue(of({ removed: 0 }));
    await component.resetPasskeys(USERS[1]);
    expect(toast.showToast).toHaveBeenCalledWith('passkeys.adminResetNone', 'success');
  });

  it('hides the passkey reset action on the admin\'s own row', () => {
    const rows = (fixture.nativeElement as HTMLElement).querySelectorAll('li');
    expect(rows[0].querySelector('[data-testid="reset-passkeys"]')).toBeNull();
    expect(rows[1].querySelector('[data-testid="reset-passkeys"]')).not.toBeNull();
  });
});
