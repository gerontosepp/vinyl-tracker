import { TestBed } from '@angular/core/testing';
import { ApplicationRef } from '@angular/core';
import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { ApiService } from './api.service';
import { SILENT_AUTH_CHECK } from '../interceptors/auth-context';

describe('ApiService label photos', () => {
  let service: ApiService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [provideHttpClient(), provideHttpClientTesting()],
    });
    service = TestBed.inject(ApiService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  it('uploads the photo as raw JPEG body', () => {
    const photo = new Blob(['jpeg'], { type: 'image/jpeg' });
    let result: unknown;
    service.uploadLabelPhoto(photo).subscribe((r) => (result = r));

    const req = http.expectOne('/api/label-photos');
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toBe(photo);
    expect(req.request.headers.get('Content-Type')).toBe('image/jpeg');
    req.flush({ id: 1, pendingCount: 4 });
    expect(result).toEqual({ id: 1, pendingCount: 4 });
  });

  it('falls back to image/jpeg for blobs without type', () => {
    service.uploadLabelPhoto(new Blob(['x'])).subscribe();
    const req = http.expectOne('/api/label-photos');
    expect(req.request.headers.get('Content-Type')).toBe('image/jpeg');
    req.flush({ id: 2, pendingCount: 1 });
  });

  it('loads label photos as a resource with optional status and limit', async () => {
    const filtered = TestBed.runInInjectionContext(() => service.labelPhotosResource('pending', 1));
    TestBed.tick();
    const req = http.expectOne((r) => r.url === '/api/label-photos');
    expect(req.request.params.get('status')).toBe('pending');
    expect(req.request.params.get('limit')).toBe('1');
    req.flush({ photos: [], pendingCount: 3 });
    await TestBed.inject(ApplicationRef).whenStable();
    expect(filtered.value()).toEqual({ photos: [], pendingCount: 3 });

    TestBed.runInInjectionContext(() => service.labelPhotosResource());
    TestBed.tick();
    const all = http.expectOne((r) => r.url === '/api/label-photos');
    expect(all.request.params.keys()).toEqual([]);
    all.flush({ photos: [], pendingCount: 0 });
  });

  it('sets and resets the custom sort string of a record', () => {
    service.updateRecordSortKey(42, 'Paul, Les').subscribe();
    const set = http.expectOne('/api/records/42/sort-key');
    expect(set.request.method).toBe('PATCH');
    expect(set.request.body).toEqual({ sort_key: 'Paul, Les' });
    set.flush({});

    service.updateRecordSortKey(42, null).subscribe();
    const reset = http.expectOne('/api/records/42/sort-key');
    expect(reset.request.body).toEqual({ sort_key: null });
    reset.flush({});
  });

  it('deletes label photos one by one or by status', () => {
    expect(service.labelPhotoImageUrl(7)).toBe('/api/label-photos/7/image');

    service.deleteLabelPhoto(7).subscribe();
    const single = http.expectOne('/api/label-photos/7');
    expect(single.request.method).toBe('DELETE');
    single.flush(null);

    service.deleteLabelPhotos('pending').subscribe();
    const pending = http.expectOne((r) => r.url === '/api/label-photos');
    expect(pending.request.method).toBe('DELETE');
    expect(pending.request.params.get('status')).toBe('pending');
    pending.flush({ deleted: 3, pendingCount: 0 });

    service.deleteLabelPhotos().subscribe();
    const everything = http.expectOne((r) => r.url === '/api/label-photos');
    expect(everything.request.params.keys()).toEqual([]);
    everything.flush({ deleted: 1, pendingCount: 0 });
  });

  it('queues, resolves and configures the automatic label identification', () => {
    service.identifyLabelPhoto(4).subscribe();
    const identify = http.expectOne('/api/label-photos/4/identify');
    expect(identify.request.method).toBe('POST');
    identify.flush({});

    service.resolveLabelPhoto(4, 'identified', 1622788).subscribe();
    const resolve = http.expectOne('/api/label-photos/4');
    expect(resolve.request.method).toBe('PATCH');
    expect(resolve.request.body).toEqual({ status: 'identified', discogsId: 1622788 });
    resolve.flush({});
  });

  describe('manual records', () => {
    it('creates, updates and uploads the cover of a manual record', () => {
      const request = { artist: 'Die Sterne', title: 'Posen', format: 'LP' };
      service.createManualRecord(request).subscribe();
      const create = http.expectOne({ method: 'POST', url: '/api/records/manual' });
      expect(create.request.body).toEqual(request);
      create.flush({ record: {} });

      service.updateManualRecord(-3, request).subscribe();
      http.expectOne({ method: 'PUT', url: '/api/records/-3/manual' }).flush({});

      const cover = new Blob(['png'], { type: 'image/png' });
      service.uploadRecordCover(-3, cover).subscribe();
      const upload = http.expectOne({ method: 'PUT', url: '/api/records/-3/cover' });
      expect(upload.request.body).toBe(cover);
      expect(upload.request.headers.get('Content-Type')).toBe('image/png');
      upload.flush({});
    });

    it('loads the details of a specific copy', () => {
      service.getRecordDetails(1001, 555).subscribe();
      http.expectOne({ method: 'GET', url: '/api/records/1001?instance_id=555' }).flush({});
      service.getRecordDetails(1001).subscribe();
      http.expectOne({ method: 'GET', url: '/api/records/1001' }).flush({});
    });

    it('checks a manual record on Discogs and takes it over', () => {
      service.getDiscogsCandidates(-3).subscribe((candidates) => {
        expect(candidates[0].discogsId).toBe(1001);
      });
      http
        .expectOne({ method: 'GET', url: '/api/records/-3/discogs-candidates' })
        .flush([{ discogsId: 1001, title: 'Posen', matchedBy: 'barcode', inCollection: [] }]);

      const request = { releaseId: 1001, mode: 'merge' as const, targetInstanceId: 55 };
      service.takeOverManualRecord(-3, request).subscribe((result) => {
        expect(result.instanceId).toBe(55);
      });
      const takeover = http.expectOne({ method: 'POST', url: '/api/records/-3/takeover' });
      expect(takeover.request.body).toEqual(request);
      takeover.flush({ record: {}, instanceId: 55, mode: 'merge' });
    });

    it('filters the collection by source', () => {
      service.getCollection(1, 50, 0, 'artist', 'asc', '', 'all', [], '', undefined, false, { source: 'manual' }).subscribe();
      const req = http.expectOne((r) => r.url === '/api/collection');
      expect(req.request.params.get('source')).toBe('manual');
      req.flush({ releases: [], pagination: {} });
    });

    it('passes covers of manual records through instead of proxying them', () => {
      expect(service.getProxiedImageUrl('/api/covers/u?v=1')).toBe('/api/covers/u?v=1');
    });
  });
});

describe('ApiService scanBarcode', () => {
  let service: ApiService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [provideHttpClient(), provideHttpClientTesting()],
    });
    service = TestBed.inject(ApiService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  it('sends only the barcode for a normal scan', () => {
    service.scanBarcode('4006381333931').subscribe();
    const req = http.expectOne('/api/scan');
    expect(req.request.body).toEqual({ barcode: '4006381333931' });
    req.flush({ success: true, message: 'ok' });
  });

  it('sends identify for a scan in identify mode', () => {
    service.scanBarcode('4006381333931', true).subscribe();
    const req = http.expectOne('/api/scan');
    expect(req.request.body).toEqual({ barcode: '4006381333931', identify: true });
    req.flush({ success: true, message: 'ok' });
  });
});

describe('ApiService want-to-have', () => {
  let service: ApiService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({ providers: [provideHttpClient(), provideHttpClientTesting()] });
    service = TestBed.inject(ApiService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  it('lists, adds, removes and moves entries', () => {
    service.getWantToHave().subscribe();
    http.expectOne({ url: '/api/want-to-have', method: 'GET' }).flush([]);

    service.addWantToHave(7).subscribe();
    const add = http.expectOne({ url: '/api/want-to-have', method: 'POST' });
    expect(add.request.body).toEqual({ discogs_id: 7 });
    add.flush({});

    service.removeWantToHave(3).subscribe();
    http.expectOne({ url: '/api/want-to-have/3', method: 'DELETE' }).flush(null);

    service.wantToHaveToCollection(3).subscribe();
    http.expectOne({ url: '/api/want-to-have/3/to-collection', method: 'POST' }).flush({ added: 1, removed: 0 });
  });

  it('loads the online sources of an entry and the stats of one version', () => {
    service.getWantToHaveSources(3).subscribe();
    http.expectOne({ url: '/api/want-to-have/3/sources', method: 'GET' }).flush({});

    service.getWantToHaveVersionStats(3, 42).subscribe();
    http.expectOne({ url: '/api/want-to-have/3/sources/42/stats', method: 'GET' }).flush({});
  });

  it('marks the start-up session check as silent', () => {
    service.getUser(true).subscribe();
    const req = http.expectOne({ url: '/api/users/me', method: 'GET' });
    expect(req.request.context.get(SILENT_AUTH_CHECK)).toBe(true);
    req.flush({ id: 1, username: 'user' });

    service.getUser().subscribe();
    const normal = http.expectOne({ url: '/api/users/me', method: 'GET' });
    expect(normal.request.context.get(SILENT_AUTH_CHECK)).toBe(false);
    normal.flush({ id: 1, username: 'user' });
  });
});

describe('ApiService collection, analytics and settings', () => {
  let service: ApiService;
  let http: HttpTestingController;

  beforeEach(() => {
    TestBed.configureTestingModule({ providers: [provideHttpClient(), provideHttpClientTesting()] });
    service = TestBed.inject(ApiService);
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => http.verify());

  it('deletes a scan and resets the listening history', () => {
    service.deleteScan(5).subscribe();
    http.expectOne({ url: '/api/scan/5', method: 'DELETE' }).flush(null);

    service.resetAllListens().subscribe();
    const req = http.expectOne({ url: '/api/scan/all', method: 'DELETE' });
    req.flush({ deletedCount: 12 });
  });

  it('loads recent listens, top records and top artists with date params', () => {
    service.getRecentListens('2026-01-01', '2026-01-07').subscribe();
    let req = http.expectOne((r) => r.url === '/api/analytics/recent');
    expect(req.request.params.get('from')).toBe('2026-01-01');
    expect(req.request.params.get('to')).toBe('2026-01-07');
    req.flush([]);

    service.getTopRecords('2026-01-01', '2026-01-07').subscribe();
    req = http.expectOne((r) => r.url === '/api/analytics/top');
    expect(req.request.params.get('from')).toBe('2026-01-01');
    req.flush([]);

    service.getTopArtists(undefined, '2026-01-07').subscribe();
    req = http.expectOne((r) => r.url === '/api/analytics/top-artists');
    expect(req.request.params.get('to')).toBe('2026-01-07');
    req.flush([]);
  });

  it('loads the collection value and the genre breakdown', () => {
    service.getCollectionValue().subscribe();
    http.expectOne({ url: '/api/analytics/collection/value', method: 'GET' }).flush({});

    service.getGenreBreakdown().subscribe();
    http.expectOne({ url: '/api/analytics/collection/genres', method: 'GET' }).flush([]);
  });

  it('updates the condition of a record', () => {
    service.updateRecordCondition(42, { media_condition: 'Near Mint (NM or M-)', sleeve_condition: 'Very Good Plus (VG+)' }).subscribe();
    const req = http.expectOne({ url: '/api/records/42/condition', method: 'PATCH' });
    expect(req.request.body).toEqual({ media_condition: 'Near Mint (NM or M-)', sleeve_condition: 'Very Good Plus (VG+)' });
    req.flush({});
  });

  it('logs a listen for a record', () => {
    service.logRecordListen(42).subscribe();
    const req = http.expectOne({ url: '/api/records/42/listen', method: 'POST' });
    expect(req.request.body).toEqual({});
    req.flush({});
  });

  it('logs in, registers, resets the password and logs out', () => {
    service.loginUser('user', 'pw').subscribe();
    let req = http.expectOne({ url: '/api/users/login', method: 'POST' });
    expect(req.request.body).toEqual({ username: 'user', password: 'pw' });
    req.flush({ id: 1, username: 'user' });

    service.registerUser('user', 'pw').subscribe();
    req = http.expectOne({ url: '/api/users/register', method: 'POST' });
    expect(req.request.body).toEqual({ username: 'user', password: 'pw' });
    req.flush({});

    service.resetPassword('user', 'new', 'token').subscribe();
    req = http.expectOne({ url: '/api/users/reset-password', method: 'POST' });
    expect(req.request.body).toEqual({ username: 'user', newPassword: 'new', discogsToken: 'token' });
    req.flush({});

    service.logoutUser().subscribe();
    req = http.expectOne({ url: '/api/users/logout', method: 'POST' });
    expect(req.request.body).toEqual({});
    req.flush(null);
  });

  it('updates the Discogs settings with an optional password', () => {
    service.updateDiscogsSettings('token', 'discogs_user', 'pw').subscribe();
    let req = http.expectOne({ url: '/api/users/me/discogs', method: 'PUT' });
    expect(req.request.body).toEqual({ token: 'token', discogsUsername: 'discogs_user', password: 'pw' });
    req.flush({});

    service.updateDiscogsSettings('token2', 'discogs_user').subscribe();
    req = http.expectOne({ url: '/api/users/me/discogs', method: 'PUT' });
    expect(req.request.body).toEqual({ token: 'token2', discogsUsername: 'discogs_user', password: undefined });
    req.flush({});
  });

  it('builds all collection query params and forces a sync', () => {
    service
      .getCollection(2, 40, 1, 'year', 'desc', 'Beatles', 'vinyl', ['Jazz', 'Rock'], '1970-1972', '2025-01-01', true, {
        storage_unit: '3',
        compartment: 2,
        source: 'manual',
      })
      .subscribe();
    const req = http.expectOne((r) => r.url === '/api/collection');
    expect(req.request.params.get('page')).toBe('2');
    expect(req.request.params.get('per_page')).toBe('40');
    expect(req.request.params.get('min_plays')).toBe('1');
    expect(req.request.params.get('sort')).toBe('year');
    expect(req.request.params.get('sort_order')).toBe('desc');
    expect(req.request.params.get('search')).toBe('Beatles');
    expect(req.request.params.get('category')).toBe('vinyl');
    expect(req.request.params.getAll('genres')).toEqual(['Jazz', 'Rock']);
    expect(req.request.params.get('years')).toBe('1970-1972');
    expect(req.request.params.get('not_played_since')).toBe('2025-01-01');
    expect(req.request.params.get('unplayed_only')).toBe('true');
    expect(req.request.params.get('storage_unit')).toBe('3');
    expect(req.request.params.get('compartment')).toBe('2');
    expect(req.request.params.get('source')).toBe('manual');
    req.flush({ releases: [], pagination: {} });

    service.forceSyncCollection().subscribe();
    http.expectOne({ url: '/api/collection/sync', method: 'POST' }).flush({ added: 1, removed: 0 });
  });

  it('removes a release, prints, exports and restores the collection', () => {
    service.removeReleaseFromCollection(42, 7).subscribe();
    let req = http.expectOne((r) => r.url === '/api/collection/releases/42' && r.method === 'DELETE');
    expect(req.request.params.get('instanceId')).toBe('7');
    req.flush(null);

    service.removeReleaseFromCollection(42).subscribe();
    req = http.expectOne((r) => r.url === '/api/collection/releases/42' && r.method === 'DELETE');
    expect(req.request.params.keys()).toEqual([]);
    req.flush(null);

    service.print({ template: 'scan-list', scope: { type: 'all' }, options: { language: 'de' } }).subscribe();
    const print = http.expectOne({ url: '/api/print', method: 'POST' });
    expect(print.request.responseType).toBe('blob');
    print.flush(new Blob(['pdf']));

    service.exportCollection('pdf', { search: 'Beatles', category: 'vinyl', genres: ['Jazz'], sort: 'year' }).subscribe();
    const exportReq = http.expectOne((r) => r.url === '/api/collection/export');
    expect(exportReq.request.responseType).toBe('blob');
    expect(exportReq.request.params.get('format')).toBe('pdf');
    expect(exportReq.request.params.get('search')).toBe('Beatles');
    expect(exportReq.request.params.getAll('genres')).toEqual(['Jazz']);
    exportReq.flush(new Blob(['csv']));

    service.restoreCollection({ releases: [] }).subscribe();
    const restore = http.expectOne({ url: '/api/collection/restore', method: 'POST' });
    expect(restore.request.body).toEqual({ releases: [] });
    restore.flush({ format_version: 2, records_total: 0, records_added: 0, records_updated: 0, listens_added: 0, listens_skipped: 0, listen_history_included: true });
  });

  it('manages storage types, units, layout and redistribution', () => {
    service.getStorageTypes().subscribe();
    http.expectOne({ url: '/api/storage/types', method: 'GET' }).flush([]);

    service.createStorageType({ name: 'Kallax', media: 'vinyl', rows: 2, columns: 2, capacity: 70 }).subscribe();
    http.expectOne({ url: '/api/storage/types', method: 'POST' }).flush({ types: [] });

    service.updateStorageType(1, { name: 'Kallax 2x2', media: 'vinyl', rows: 2, columns: 2, capacity: 70 }).subscribe();
    http.expectOne({ url: '/api/storage/types/1', method: 'PUT' }).flush({ types: [] });

    service.deleteStorageType(1).subscribe();
    http.expectOne({ url: '/api/storage/types/1', method: 'DELETE' }).flush({ types: [] });

    service.getStorageUnits().subscribe();
    http.expectOne({ url: '/api/storage/units', method: 'GET' }).flush([]);

    service.createStorageUnit('Kallax-1', 1).subscribe();
    let req = http.expectOne({ url: '/api/storage/units', method: 'POST' });
    expect(req.request.body).toEqual({ name: 'Kallax-1', typeId: 1 });
    req.flush({ units: [] });

    service.updateStorageUnit(1, 'Wohnzimmer', 1).subscribe();
    req = http.expectOne({ url: '/api/storage/units/1', method: 'PUT' });
    expect(req.request.body).toEqual({ name: 'Wohnzimmer', typeId: 1 });
    req.flush({ units: [] });

    service.deleteStorageUnit(1).subscribe();
    http.expectOne({ url: '/api/storage/units/1', method: 'DELETE' }).flush({ units: [] });

    service.reorderStorageUnits('vinyl', [2, 1]).subscribe();
    req = http.expectOne({ url: '/api/storage/units/order', method: 'PUT' });
    expect(req.request.body).toEqual({ media: 'vinyl', unitIds: [2, 1] });
    req.flush({ units: [] });

    service.getStorageLayout().subscribe();
    http.expectOne({ url: '/api/storage/layout', method: 'GET' }).flush({ media: [] });

    service.previewRedistribution('vinyl').subscribe();
    req = http.expectOne((r) => r.url === '/api/storage/redistribute/preview');
    expect(req.request.params.get('media')).toBe('vinyl');
    req.flush({ media: 'vinyl', movedCount: 0 });

    service.redistribute('vinyl').subscribe();
    req = http.expectOne({ url: '/api/storage/redistribute', method: 'POST' });
    expect(req.request.body).toEqual({ media: 'vinyl' });
    req.flush({ media: [] });

    service.getStorageSequence('vinyl').subscribe();
    req = http.expectOne((r) => r.url === '/api/storage/sequence');
    expect(req.request.params.get('media')).toBe('vinyl');
    req.flush({ media: 'vinyl', items: [] });
  });

  it('reads and updates the Roon integration', () => {
    service.getRoonStatus().subscribe();
    http.expectOne({ url: '/api/roon/status', method: 'GET' }).flush({});

    service.getRoonZones().subscribe();
    http.expectOne({ url: '/api/roon/zones', method: 'GET' }).flush([]);

    service.updateRoonSettings({ roonHost: '192.168.1.50', roonPort: 9330, roonZoneId: 'z1' }).subscribe();
    const req = http.expectOne({ url: '/api/roon/settings', method: 'POST' });
    expect(req.request.body).toEqual({ roonHost: '192.168.1.50', roonPort: 9330, roonZoneId: 'z1' });
    req.flush({});

    service.playOnRoon({ artist: 'The Beatles', title: 'Abbey Road', zoneId: 'z1' }).subscribe();
    const play = http.expectOne({ url: '/api/roon/play', method: 'POST' });
    expect(play.request.body).toEqual({ artist: 'The Beatles', title: 'Abbey Road', zoneId: 'z1' });
    play.flush({ success: true, message: 'ok' });
  });

  it('proxies only real Discogs image URLs', () => {
    expect(service.getProxiedImageUrl('https://i.discogs.com/abc.jpg')).toBe(
      '/api/proxy/image?url=https%3A%2F%2Fi.discogs.com%2Fabc.jpg'
    );
    expect(service.getProxiedImageUrl('https://example.com/abc.jpg')).toBe('https://example.com/abc.jpg');
    expect(service.getProxiedImageUrl('')).toBe('');
  });

  it('calls the passkey login, registration and management endpoints', () => {
    service.startPasskeyLogin().subscribe();
    let req = http.expectOne('/api/users/passkeys/login/start');
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({});
    req.flush({ challengeId: 'c1', options: {} });

    const assertion = { id: 'cred', rawId: 'cred', type: 'public-key', response: {} };
    service.finishPasskeyLogin('c1', assertion).subscribe();
    req = http.expectOne('/api/users/passkeys/login/finish');
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({ challengeId: 'c1', credential: assertion });
    req.flush({ id: 1, username: 'user' });

    service.listPasskeys().subscribe();
    req = http.expectOne('/api/users/passkeys');
    expect(req.request.method).toBe('GET');
    req.flush([]);

    service.startPasskeyRegistration('Password123!').subscribe();
    req = http.expectOne('/api/users/passkeys/register/start');
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({ password: 'Password123!' });
    req.flush({ challengeId: 'c2', options: {} });

    service.finishPasskeyRegistration('c2', 'MacBook', assertion).subscribe();
    req = http.expectOne('/api/users/passkeys/register/finish');
    expect(req.request.method).toBe('POST');
    expect(req.request.body).toEqual({ challengeId: 'c2', name: 'MacBook', credential: assertion });
    req.flush({ id: 7, name: 'MacBook', createdAt: '2026-12-19T10:00:00Z' });

    service.deletePasskey(7, 'Password123!').subscribe();
    req = http.expectOne('/api/users/passkeys/7');
    expect(req.request.method).toBe('DELETE');
    expect(req.request.body).toEqual({ password: 'Password123!' });
    req.flush(null);

    service.resetUserPasskeys(3).subscribe();
    req = http.expectOne('/api/users/3/passkeys');
    expect(req.request.method).toBe('DELETE');
    req.flush({ removed: 2 });
  });

  it('manages personal MCP tokens', () => {
    service.listMcpTokens().subscribe();
    let req = http.expectOne({ url: '/api/users/me/mcp-tokens', method: 'GET' });
    req.flush([]);

    service.createMcpToken('Claude Desktop').subscribe();
    req = http.expectOne({ url: '/api/users/me/mcp-tokens', method: 'POST' });
    expect(req.request.body).toEqual({ name: 'Claude Desktop' });
    req.flush({
      id: 1,
      name: 'Claude Desktop',
      prefix: 'vtm_abcd1234',
      token: 'vtm_secret',
      createdAt: '2026-12-25T10:00:00Z',
    });

    service.revokeMcpToken(1).subscribe();
    req = http.expectOne({ url: '/api/users/me/mcp-tokens/1', method: 'DELETE' });
    req.flush(null);
  });
});
