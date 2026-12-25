import { ComponentFixture, TestBed } from '@angular/core/testing';
import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { of, throwError } from 'rxjs';
import { McpSettingsComponent } from './mcp-settings.component';
import { ApiService } from '../../../../core/services/api.service';
import { LanguageService } from '../../../../core/services/language.service';
import { ToastService } from '../../../../core/services/toast.service';
import { CreatedMcpToken, McpTokenInfo } from '../../../../core/types';

const TOKEN: McpTokenInfo = {
  id: 7,
  name: 'Claude Desktop',
  prefix: 'vtm_abcd1234',
  createdAt: '2026-12-25T10:00:00Z',
  lastUsedAt: null,
};

const CREATED: CreatedMcpToken = {
  id: 8,
  name: 'Cursor',
  prefix: 'vtm_efgh5678',
  token: 'vtm_efgh5678_abcdefghijklmnopqrstuvwxyz0123456789',
  createdAt: '2026-12-25T11:00:00Z',
};

describe('McpSettingsComponent', () => {
  let fixture: ComponentFixture<McpSettingsComponent>;
  let component: McpSettingsComponent;
  let api: {
    listMcpTokens: ReturnType<typeof vi.fn>;
    createMcpToken: ReturnType<typeof vi.fn>;
    revokeMcpToken: ReturnType<typeof vi.fn>;
  };
  let toast: { showToast: ReturnType<typeof vi.fn> };

  const createComponent = async (): Promise<void> => {
    fixture = TestBed.createComponent(McpSettingsComponent);
    component = fixture.componentInstance;
    fixture.detectChanges();
    await fixture.whenStable();
    fixture.detectChanges();
  };

  beforeEach(async () => {
    api = {
      listMcpTokens: vi.fn(() => of([])),
      createMcpToken: vi.fn(() => of(CREATED)),
      revokeMcpToken: vi.fn(() => of(void 0)),
    };
    toast = { showToast: vi.fn() };
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: vi.fn().mockResolvedValue(undefined) },
      configurable: true,
    });

    await TestBed.configureTestingModule({
      imports: [McpSettingsComponent],
      providers: [
        { provide: ApiService, useValue: api },
        { provide: ToastService, useValue: toast },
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

  it('shows the endpoint URL based on the current origin and the empty state', () => {
    expect(component.endpointUrl).toBe(`${window.location.origin}/api/mcp`);
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('mcp.endpointTitle');
    expect(text).toContain('mcp.empty');
  });

  it('loads and renders tokens without exposing a token value', async () => {
    api.listMcpTokens.mockReturnValue(of([TOKEN]));
    await component.load();
    fixture.detectChanges();

    expect(component.tokens()).toEqual([TOKEN]);
    const text = (fixture.nativeElement as HTMLElement).textContent ?? '';
    expect(text).toContain('Claude Desktop');
    expect(text).toContain('vtm_abcd1234');
    expect(text).toContain('mcp.neverUsed');
  });

  it('creates a token, shows it exactly once and clears the form', async () => {
    api.listMcpTokens.mockReturnValue(of([TOKEN]));
    component.newName = '  Cursor  ';
    await component.create();
    fixture.detectChanges();

    expect(api.createMcpToken).toHaveBeenCalledWith('Cursor');
    expect(component.newName).toBe('');
    expect(component.createdToken()).toEqual(CREATED);
    expect(toast.showToast).toHaveBeenCalledWith('mcp.created', 'success');
    const createdBox = fixture.nativeElement.querySelector(
      '[data-testid="mcp-token-created"]'
    ) as HTMLElement;
    expect(createdBox.textContent).toContain(CREATED.token);

    component.closeCreated();
    fixture.detectChanges();
    expect(component.createdToken()).toBeNull();
    expect(fixture.nativeElement.querySelector('[data-testid="mcp-token-created"]')).toBeNull();
    expect((fixture.nativeElement as HTMLElement).textContent).not.toContain(CREATED.token);
  });

  it('does nothing without a name', async () => {
    component.newName = '   ';
    await component.create();
    expect(api.createMcpToken).not.toHaveBeenCalled();
  });

  it('shows a friendly message when the token limit is reached', async () => {
    api.createMcpToken.mockReturnValue(
      throwError(() => new HttpErrorResponse({ status: 409, error: { detail: 'too many' } }))
    );
    component.newName = 'one too many';
    await component.create();
    expect(toast.showToast).toHaveBeenCalledWith('mcp.tooManyTokens', 'error');
  });

  it('shows a friendly message for an invalid name', async () => {
    api.createMcpToken.mockReturnValue(
      throwError(() => new HttpErrorResponse({ status: 400, error: { detail: 'invalid' } }))
    );
    component.newName = 'x'.repeat(101);
    await component.create();
    expect(toast.showToast).toHaveBeenCalledWith('mcp.invalidName', 'error');
  });

  it('reports load errors', async () => {
    api.listMcpTokens.mockReturnValue(throwError(() => new Error('network')));
    await component.load();
    expect(toast.showToast).toHaveBeenCalledWith('network', 'error');
  });

  it('copies the one-time token to the clipboard', async () => {
    component.createdToken.set(CREATED);
    await component.copyToken();
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith(CREATED.token);
    expect(toast.showToast).toHaveBeenCalledWith('mcp.copied', 'success');
  });

  it('reports clipboard failures', async () => {
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: vi.fn().mockRejectedValue(new Error('denied')) },
      configurable: true,
    });
    component.createdToken.set(CREATED);
    await component.copyToken();
    expect(toast.showToast).toHaveBeenCalledWith('mcp.copyError', 'error');
  });

  it('revokes a token only after confirmation', async () => {
    api.listMcpTokens.mockReturnValue(of([TOKEN]));
    await component.load();

    component.startRemove(7);
    expect(component.removingId()).toBe(7);
    expect(api.revokeMcpToken).not.toHaveBeenCalled();

    component.cancelRemove();
    expect(component.removingId()).toBeNull();
    expect(api.revokeMcpToken).not.toHaveBeenCalled();

    api.listMcpTokens.mockReturnValue(of([]));
    component.startRemove(7);
    await component.confirmRemove(7);
    expect(api.revokeMcpToken).toHaveBeenCalledWith(7);
    expect(toast.showToast).toHaveBeenCalledWith('mcp.revoked', 'success');
    expect(component.tokens()).toEqual([]);
  });

  it('reports revoke errors', async () => {
    api.revokeMcpToken.mockReturnValue(throwError(() => new Error('boom')));
    await component.confirmRemove(7);
    expect(toast.showToast).toHaveBeenCalledWith('boom', 'error');
  });
});
