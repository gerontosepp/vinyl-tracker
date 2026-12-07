import { Component, AfterViewInit, OnDestroy, inject, signal, effect, output, ChangeDetectionStrategy } from '@angular/core';

import { HttpErrorResponse } from '@angular/common/http';
import { FormsModule } from '@angular/forms';
import { Html5QrcodeScanner } from 'html5-qrcode';
import { AuthService } from '../../../core/services/auth.service';
import { ApiService } from '../../../core/services/api.service';
import { ToastService } from '../../../core/services/toast.service';
import { WantToHaveService } from '../../../core/services/want-to-have.service';
import { ScannerService } from '../../../core/services/scanner.service';
import { TranslatePipe } from '../../../core/pipes/translate.pipe';
import { getErrorMessage } from '../../../core/utils/error';
import { ScanResult, DiscogsMatch, SyncResult, StoragePlacement } from '../../../core/types';
import { StoragePlacementComponent } from '../storage-placement/storage-placement.component';
import { LabelPhotoCaptureComponent } from '../label-photo-capture/label-photo-capture.component';
import { RecordRef } from '../../../features/collection/components/record-detail-modal/record-ref';
import { firstValueFrom } from 'rxjs';
import { HelpLinkComponent } from '../help-link/help-link.component';
import { ManualRecordFormComponent, ManualRecordPrefill } from '../manual-record-form/manual-record-form.component';

@Component({
  selector: 'app-barcode-scanner',
  standalone: true,
  imports: [
    FormsModule,
    TranslatePipe,
    StoragePlacementComponent,
    LabelPhotoCaptureComponent,
    HelpLinkComponent,
    ManualRecordFormComponent,
  ],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="flex flex-col items-center p-4 h-full">
      <h2 class="text-xl font-bold mb-4 text-gray-900 dark:text-gray-100 flex items-center gap-1">
        {{ 'scanner.title' | translate }}
        <app-help-link anchor="scannen" />
      </h2>

      @if (isScanning()) {
        <!-- Identify mode (#294): show the record instead of logging a listen -->
        <div class="w-full max-w-md mb-4 flex items-center justify-between gap-3 px-4 py-3 bg-white dark:bg-slate-800 rounded-xl border border-slate-200/80 dark:border-slate-700">
          <div class="min-w-0">
            <p class="text-sm font-semibold text-slate-900 dark:text-slate-100">{{ 'scanner.identifyMode' | translate }}</p>
            <p class="text-xs text-slate-500 dark:text-slate-400">{{ 'scanner.identifyHint' | translate }}</p>
          </div>
          <button
            type="button"
            role="switch"
            data-testid="identify-toggle"
            [attr.aria-checked]="scannerService.identifyMode()"
            [attr.aria-label]="'scanner.identifyMode' | translate"
            (click)="scannerService.setIdentifyMode(!scannerService.identifyMode())"
            class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors cursor-pointer"
            [class]="scannerService.identifyMode() ? 'bg-indigo-600' : 'bg-slate-300 dark:bg-slate-600'"
          >
            <span
              class="inline-block h-5 w-5 rounded-full bg-white shadow transition-transform"
              [class]="scannerService.identifyMode() ? 'translate-x-5' : 'translate-x-0.5'"
            ></span>
          </button>
        </div>

        @if (scannerService.scannerMode() === 'hardware') {
          <!-- Hardware Scanner Status Card -->
          <div class="w-full max-w-md p-6 bg-white dark:bg-slate-800 rounded-2xl shadow-sm border border-slate-200/80 dark:border-slate-700 text-center animate-fade-in">
            <div class="relative inline-flex items-center justify-center w-20 h-20 rounded-2xl bg-indigo-50 dark:bg-indigo-900/30 text-indigo-600 dark:text-indigo-400 mb-4">
              <svg class="w-10 h-10" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z" />
              </svg>
              <span class="absolute -top-1 -right-1 flex h-4 w-4">
                <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75"></span>
                <span class="relative inline-flex rounded-full h-4 w-4 bg-emerald-500 border-2 border-white dark:border-slate-800"></span>
              </span>
            </div>
            <h3 class="text-base font-bold text-slate-900 dark:text-slate-100 mb-1">
              {{ 'scanner.hardwareReady' | translate }}
            </h3>
            <p class="text-xs text-slate-500 dark:text-slate-400 font-medium">
              {{ 'scanner.hardwareHint' | translate }}
            </p>
            <div class="mt-3 inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold bg-emerald-50 text-emerald-700 dark:bg-emerald-900/30 dark:text-emerald-300 border border-emerald-200 dark:border-emerald-800/50">
              <span class="w-2 h-2 rounded-full bg-emerald-500 animate-pulse"></span>
              {{ 'scanner.badgeHardware' | translate }}
            </div>
          </div>
        } @else {
          <div
            id="reader"
            class="w-full max-w-md bg-white dark:bg-gray-800 rounded-xl overflow-hidden [&_*]:dark:text-gray-200 shadow-sm"
          ></div>
        }

        <!-- Manual Barcode Input Section on Scan Page -->
        <div class="w-full max-w-md mt-6 pt-5 border-t border-gray-200 dark:border-gray-700/80">
          <label
            for="manual-scan-input"
            class="block text-sm font-semibold text-gray-800 dark:text-gray-200 mb-2"
          >
            Oder Barcode-Nummer manuell eingeben:
          </label>
          <div class="flex gap-2">
            <div class="relative flex-1">
              <span class="absolute inset-y-0 left-0 flex items-center pl-3 pointer-events-none text-gray-400">
                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z"></path>
                </svg>
              </span>
              <input
                id="manual-scan-input"
                type="text"
                [ngModel]="manualQuery()"
                (ngModelChange)="manualQuery.set($event)"
                (keyup.enter)="searchManual()"
                placeholder="z. B. 075678645624"
                class="w-full pl-9 pr-3 py-2.5 text-sm rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-gray-100 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-indigo-500 transition-colors shadow-sm"
              />
            </div>
            <button
              (click)="searchManual()"
              [disabled]="isSearchingManual() || !manualQuery().trim()"
              class="px-4 py-2.5 bg-indigo-600 hover:bg-indigo-700 disabled:opacity-50 text-white font-medium rounded-lg text-sm transition-colors shadow-sm cursor-pointer shrink-0 flex items-center gap-1.5"
            >
              @if (isSearchingManual()) {
                <span class="animate-spin text-xs">⏳</span>
                <span>Suchen...</span>
              } @else {
                <span>Code prüfen</span>
              }
            </button>
          </div>
          <p class="text-xs text-gray-500 dark:text-gray-400 mt-1.5">
            Ziffern unter dem Strichcode auf dem Plattencover eingeben.
          </p>
        </div>

        <app-label-photo-capture />
      }

      @if (scanResult(); as result) {
        @if (result.success) {
          <!-- Success Case: Already in collection and listen logged -->
          <div
            class="mt-4 p-4 rounded-xl shadow-sm w-full max-w-md border bg-green-50 dark:bg-green-900/20 text-green-800 dark:text-green-300 border-green-200 dark:border-green-900/50"
          >
            <h3 class="font-bold flex items-center gap-2">
              <span>🎵</span> Jetzt aufgelegt!
            </h3>
            <p class="text-sm mt-1">{{ result.message }}</p>
            @if (result.record; as record) {
              <div class="mt-4 text-center">
                <img
                  [src]="apiService.getProxiedImageUrl(record.thumbUrl)"
                  alt="Cover"
                  class="w-32 h-32 mx-auto rounded-lg shadow-md object-cover"
                />
                <p class="font-semibold text-gray-900 dark:text-gray-100 mt-3">
                  {{ record.title }}
                </p>
                <p class="text-sm text-gray-600 dark:text-gray-400">{{ record.artist }}</p>
              </div>
            }
            <button
              (click)="handleReset()"
              class="mt-4 w-full px-4 py-2 bg-indigo-600 hover:bg-indigo-700 text-white font-medium rounded-lg shadow-sm transition-colors cursor-pointer"
            >
              Nächste Platte scannen
            </button>
          </div>
        } @else if (result.discogsMatches && result.discogsMatches.length > 0) {
          <!-- Not in collection, but found on Discogs! -->
          <div
            class="mt-4 p-5 rounded-xl shadow-md w-full max-w-md border bg-white dark:bg-gray-800 text-gray-900 dark:text-gray-100 border-amber-200 dark:border-amber-700/50"
          >
            <!-- Header Badge -->
            <div class="flex items-center gap-2 text-amber-700 dark:text-amber-400 text-sm font-semibold mb-3">
              <span class="text-lg">🔍</span>
              <span>Nicht in Sammlung – auf Discogs gefunden</span>
            </div>

            @if (addSuccessMessage(); as successMsg) {
              <!-- Added Successfully Notification -->
              <div class="p-4 rounded-lg bg-green-50 dark:bg-green-900/30 border border-green-200 dark:border-green-800 text-green-800 dark:text-green-300 mb-4">
                <div class="font-semibold flex items-center gap-2">
                  <span>✅</span> Erfolgreich hinzugefügt!
                </div>
                <p class="text-xs mt-1">{{ successMsg }}</p>
              </div>
              @if (placement(); as place) {
                <div class="mb-4">
                  <app-storage-placement
                    [slot]="place.slot"
                    [neighbors]="place.neighbors"
                    [moves]="place.moves"
                    [showMoves]="true"
                  />
                </div>
              }
            } @else {
              <!-- Pressings list if multiple -->
              @if (result.discogsMatches.length > 1) {
                <p class="text-xs text-gray-500 dark:text-gray-400 mb-2">
                  Mehrere Pressungen für diesen Barcode gefunden. Wähle deine Version:
                </p>
                <div class="space-y-2 mb-4 max-h-48 overflow-y-auto pr-1">
                  @for (match of result.discogsMatches; track match.id) {
                    <button
                      type="button"
                      (click)="selectedMatchId.set(match.id)"
                      [class]="
                        'w-full p-2.5 rounded-lg border text-left cursor-pointer transition-all flex items-center gap-3 ' +
                        (selectedMatchId() === match.id
                          ? 'border-indigo-500 bg-indigo-50/70 dark:bg-indigo-900/30 ring-1 ring-indigo-500'
                          : 'border-gray-200 dark:border-gray-700 hover:border-gray-300 dark:hover:border-gray-600')
                      "
                    >
                      <img
                        [src]="apiService.getProxiedImageUrl(match.thumbUrl || match.coverImage || '')"
                        alt="Thumb"
                        class="w-12 h-12 rounded object-cover flex-shrink-0 bg-gray-100 dark:bg-gray-700"
                      />
                      <div class="min-w-0 flex-1">
                        <p class="text-sm font-medium truncate">{{ match.title }}</p>
                        <p class="text-xs text-gray-500 dark:text-gray-400">
                          {{ match.year || 'Jahr unbekannt' }} • {{ match.country || 'Land n/a' }}
                        </p>
                        @if (match.format && match.format.length > 0) {
                          <span class="inline-block mt-1 text-[10px] px-1.5 py-0.5 rounded bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300">
                            {{ match.format.join(', ') }}
                          </span>
                        }
                      </div>
                    </button>
                  }
                </div>
              }

              <!-- Selected Match Details -->
              @if (getSelectedMatch(result.discogsMatches); as selected) {
                <div class="text-center my-3 p-3 rounded-lg bg-gray-50 dark:bg-gray-700/40 border border-gray-100 dark:border-gray-700">
                  <img
                    [src]="apiService.getProxiedImageUrl(selected.coverImage || selected.thumbUrl || '')"
                    alt="Cover"
                    class="w-36 h-36 mx-auto rounded-lg shadow-md object-cover"
                  />
                  <h4 class="font-bold text-gray-900 dark:text-gray-100 mt-3 text-base">
                    {{ selected.title }}
                  </h4>
                  <p class="text-xs text-gray-500 dark:text-gray-400 mt-1">
                    {{ selected.year || 'Unbekanntes Jahr' }} • {{ selected.country || 'International' }}
                  </p>
                  @if (selected.format && selected.format.length > 0) {
                    <div class="flex flex-wrap justify-center gap-1 mt-2">
                      @for (fmt of selected.format; track fmt) {
                        <span class="text-[11px] px-2 py-0.5 rounded-full bg-indigo-100 dark:bg-indigo-900/40 text-indigo-800 dark:text-indigo-300">
                          {{ fmt }}
                        </span>
                      }
                    </div>
                  }
                </div>

                @if (addErrorMessage(); as errorMsg) {
                  <div class="p-2.5 mb-3 rounded text-xs bg-red-50 dark:bg-red-900/30 text-red-700 dark:text-red-300 border border-red-200 dark:border-red-800">
                    {{ errorMsg }}
                  </div>
                }

                <!-- Add to Discogs Button -->
                <button
                  (click)="addToDiscogs(selected.id)"
                  [disabled]="isAddingToCollection() || isAddingWanted()"
                  class="w-full flex items-center justify-center gap-2 px-4 py-2.5 bg-emerald-600 hover:bg-emerald-700 disabled:opacity-50 text-white font-medium rounded-lg shadow transition-colors cursor-pointer"
                >
                  @if (isAddingToCollection()) {
                    <span class="animate-spin text-sm">⏳</span>
                    <span>Wird zu Discogs hinzugefügt...</span>
                  } @else {
                    <span>➕</span>
                    <span>Zu Discogs hinzufügen & synchronisieren</span>
                  }
                </button>

                <!-- Save for listening first (#310) -->
                @if (addSuccessMessage()) {
                  <!-- Already added to the collection -->
                } @else if (wantList.has(selected.id)) {
                  <p class="mt-2 text-center text-sm font-semibold text-sky-700 dark:text-sky-300" data-testid="scanner-want-listed">
                    {{ 'wantToHave.alreadyListed' | translate }}
                  </p>
                } @else {
                  <button
                    type="button"
                    (click)="addToWantToHave(selected)"
                    [disabled]="isAddingToCollection() || isAddingWanted()"
                    data-testid="scanner-want"
                    class="w-full mt-2 px-4 py-2.5 border border-slate-300 dark:border-slate-600 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-700 disabled:opacity-50 font-medium rounded-lg transition-colors cursor-pointer"
                  >
                    {{ 'wantToHave.add' | translate }}
                  </button>
                }
              }
            }

            <button
              type="button"
              (click)="openManualForm()"
              data-testid="scanner-add-manual"
              class="mt-3 w-full px-4 py-2 border border-indigo-300 dark:border-indigo-700 text-indigo-700 dark:text-indigo-300 hover:bg-indigo-50 dark:hover:bg-indigo-900/30 rounded-lg text-sm font-medium transition-colors cursor-pointer"
            >
              {{ 'scanner.addManual' | translate }}
            </button>

            <button
              (click)="handleReset()"
              class="mt-3 w-full px-4 py-2 border border-gray-300 dark:border-gray-600 text-gray-700 dark:text-gray-300 hover:bg-gray-50 dark:hover:bg-gray-700 rounded-lg text-sm font-medium transition-colors cursor-pointer"
            >
              Abbrechen / Neu scannen
            </button>
          </div>
        } @else {
          <!-- Error / Not found anywhere -->
          <div
            class="mt-4 p-5 rounded-xl shadow-sm w-full max-w-md border bg-red-50 dark:bg-red-900/20 text-red-800 dark:text-red-300 border-red-200 dark:border-red-900/50"
          >
            <h3 class="font-bold flex items-center gap-2">
              <span>⚠️</span> Nicht gefunden
            </h3>
            <p class="text-sm mt-1">{{ result.message }}</p>

            <!-- Manual barcode / title fallback search -->
            <div class="mt-4 pt-3 border-t border-red-200 dark:border-red-800/60 text-left">
              <label
                for="manual-scan-fallback-input"
                class="block text-xs font-semibold text-red-900 dark:text-red-200 mb-1.5"
              >
                Code korrigieren oder Album manuell suchen:
              </label>
              <div class="flex gap-2">
                <input
                  id="manual-scan-fallback-input"
                  type="text"
                  [ngModel]="manualQuery()"
                  (ngModelChange)="manualQuery.set($event)"
                  (keyup.enter)="searchManual()"
                  placeholder="Barcode oder Album/Künstler eingeben"
                  class="flex-1 px-3 py-2 text-sm rounded-lg border border-red-300 dark:border-red-700 bg-white dark:bg-gray-800 text-gray-900 dark:text-gray-100 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-indigo-500"
                />
                <button
                  (click)="searchManual()"
                  [disabled]="isSearchingManual() || !manualQuery().trim()"
                  class="px-4 py-2 bg-indigo-600 hover:bg-indigo-700 disabled:opacity-50 text-white rounded-lg text-sm font-medium transition-colors cursor-pointer shrink-0"
                >
                  @if (isSearchingManual()) {
                    ⏳
                  } @else {
                    Suchen
                  }
                </button>
              </div>
            </div>

            <button
              type="button"
              (click)="openManualForm()"
              data-testid="scanner-add-manual"
              class="mt-3 w-full px-4 py-2 border border-indigo-300 dark:border-indigo-700 text-indigo-700 dark:text-indigo-300 hover:bg-indigo-50 dark:hover:bg-indigo-900/30 rounded-lg text-sm font-medium transition-colors cursor-pointer"
            >
              {{ 'scanner.addManual' | translate }}
            </button>

            <button
              (click)="handleReset()"
              class="mt-4 w-full px-4 py-2 bg-slate-200 dark:bg-slate-700 hover:bg-slate-300 dark:hover:bg-slate-600 text-slate-800 dark:text-slate-200 rounded-lg cursor-pointer text-sm font-medium transition-colors"
            >
              Erneut scannen
            </button>
          </div>
        }
      }

      @if (manualPrefill(); as prefill) {
        <app-manual-record-form [prefill]="prefill" (closed)="manualPrefill.set(null)" />
      }
    </div>
  `,
})
export class BarcodeScannerComponent implements AfterViewInit, OnDestroy {
  readonly authService = inject(AuthService);
  readonly apiService = inject(ApiService);
  readonly toastService = inject(ToastService);
  readonly scannerService = inject(ScannerService);

  readonly scanResult = signal<ScanResult | null>(null);
  /** A scan in identify mode found a record of the collection (#294). */
  readonly identified = output<RecordRef>();
  readonly isScanning = signal<boolean>(true);
  readonly isAddingToCollection = signal<boolean>(false);
  readonly isAddingWanted = signal<boolean>(false);
  readonly wantList = inject(WantToHaveService);
  readonly selectedMatchId = signal<number | null>(null);
  readonly addSuccessMessage = signal<string | null>(null);
  /** Where the newly added record belongs on the shelf (only with configured shelves). */
  readonly placement = signal<StoragePlacement | null>(null);
  readonly addErrorMessage = signal<string | null>(null);
  readonly manualQuery = signal<string>('');
  readonly isSearchingManual = signal<boolean>(false);
  /** Open manual record form (#242) for a record that is not on Discogs. */
  readonly manualPrefill = signal<ManualRecordPrefill | null>(null);
  /** Last scanned or entered code. */
  private readonly lastCode = signal<string>('');

  private scanner: Html5QrcodeScanner | null = null;
  private timerId: ReturnType<typeof setTimeout> | null = null;
  private resultResetTimerId: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    void this.wantList.ensureLoaded();
    effect(() => {
      // Consume the trigger: creating the scanner again (close/open) must not replay the last scan
      const trigger = this.scannerService.consumeScanTrigger();
      if (trigger && trigger.code) {
        this.cleanupScanner();
        this.isScanning.set(false);
        this.executeBarcodeScan(trigger.code);
      }
    });
  }

  ngAfterViewInit(): void {
    if (this.scannerService.scannerMode() !== 'hardware') {
      this.timerId = setTimeout(() => this.startScanner(), 100);
    }
  }

  ngOnDestroy(): void {
    if (this.timerId) {
      clearTimeout(this.timerId);
    }
    this.clearResultResetTimer();
    this.cleanupScanner();
  }

  private async startScanner(): Promise<void> {
    const isSecure = window.isSecureContext;
    if (!isSecure) {
      this.scanResult.set({
        success: false,
        message: 'Camera access requires HTTPS or localhost.',
      });
      return;
    }

    this.cleanupScanner();

    // Clear DOM container
    const readerElement = document.getElementById('reader');
    if (!readerElement) {
      return;
    }
    readerElement.innerHTML = '';

    const scannerInstance = new Html5QrcodeScanner(
      'reader',
      { fps: 10, qrbox: { width: 250, height: 250 } },
      /* verbose= */ false
    );

    this.scanner = scannerInstance;

    try {
      scannerInstance.render(
        async (result) => {
          this.cleanupScanner();
          this.isScanning.set(false);
          await this.executeBarcodeScan(result);
        },
        () => {
          // Scanning...
        }
      );
    } catch (err) {
      console.error('Failed to render scanner', err);
    }
  }

  async executeBarcodeScan(barcode: string): Promise<void> {
    const user = this.authService.user();
    if (!user) return;

    // A new scan replaces the displayed record, so its countdown no longer applies
    this.clearResultResetTimer();

    const normalizedCode = this.scannerService.normalizeScannedCode(barcode);
    this.manualQuery.set(normalizedCode);
    this.lastCode.set(normalizedCode);
    this.isSearchingManual.set(true);

    // Fixed per request: flipping the switch while it is in flight must not change how it is handled
    const identify = this.scannerService.identifyMode();

    try {
      const apiResult: ScanResult = await firstValueFrom(
        this.apiService.scanBarcode(normalizedCode, identify)
      );
      this.handleScanResponse(apiResult, identify);
    } catch (error) {
      const errorResult = error instanceof HttpErrorResponse ? error.error : null;
      if (
        errorResult &&
        typeof errorResult === 'object' &&
        ('discogsMatches' in errorResult || 'message' in errorResult)
      ) {
        this.handleScanResponse(errorResult, identify);
      } else {
        this.scanResult.set({
          success: false,
          message: getErrorMessage(error, 'Netzwerkfehler oder Serverfehler'),
        });
      }
    } finally {
      this.isSearchingManual.set(false);
    }
  }

  private handleScanResponse(apiResult: ScanResult, identify: boolean): void {
    if (apiResult.success && apiResult.record && identify) {
      // No listen was logged: hand the record to the host and stay ready for the next scan
      this.identified.emit({
        discogsId: apiResult.record.discogsId,
        title: apiResult.record.title,
        artist: apiResult.record.artist,
        thumbUrl: apiResult.record.thumbUrl,
      });
      this.handleReset();
      return;
    }
    this.scanResult.set(apiResult);
    if (apiResult.success) {
      this.scannerService.notifyScanLogged();
      // A logged listen needs no decision: show the record for a while, then scan on (#351)
      if (!apiResult.discogsMatches?.length) {
        this.resultResetTimerId = setTimeout(() => this.handleReset(), this.scannerService.resultDisplayMs());
      }
    }
    if (apiResult.discogsMatches && apiResult.discogsMatches.length > 0) {
      this.selectedMatchId.set(apiResult.discogsMatches[0].id);
    }
  }

  /** Pre-fills the barcode when the last code was one (and not a title search). */
  openManualForm(): void {
    const code = this.lastCode().replace(/\s/g, '');
    this.manualPrefill.set({ barcode: /^\d{8,14}$/.test(code) ? code : null });
  }

  searchManual(): void {
    const q = this.manualQuery().trim();
    if (!q) return;
    this.cleanupScanner();
    this.isScanning.set(false);
    this.executeBarcodeScan(q);
  }

  private cleanupScanner(): void {
    if (this.scanner) {
      try {
        this.scanner.clear();
      } catch {
        // ignore errors
      }
      this.scanner = null;
    }
  }

  getSelectedMatch(matches: DiscogsMatch[]): DiscogsMatch | null {
    if (!matches || matches.length === 0) return null;
    const currentId = this.selectedMatchId();
    if (currentId !== null) {
      const found = matches.find((m) => m.id === currentId);
      if (found) return found;
    }
    return matches[0];
  }

  async addToWantToHave(match: DiscogsMatch): Promise<void> {
    this.isAddingWanted.set(true);
    try {
      await this.wantList.add(match.id, match.title);
    } finally {
      this.isAddingWanted.set(false);
    }
  }

  async addToDiscogs(releaseId: number): Promise<void> {
    this.isAddingToCollection.set(true);
    this.addErrorMessage.set(null);
    try {
      const syncResult: SyncResult = await firstValueFrom(
        this.apiService.addReleaseToCollection(releaseId)
      );
      this.addSuccessMessage.set(
        `Platte erfolgreich zu Discogs hinzugefügt und synchronisiert! (${syncResult.added} neu synchronisiert)`
      );
      this.placement.set(syncResult.placement ?? null);
      this.toastService.showToast(
        'Erfolgreich zu deiner Discogs-Sammlung hinzugefügt!',
        'success'
      );
      this.scannerService.notifyScanLogged();
    } catch (err) {
      const msg = getErrorMessage(err, 'Fehler beim Hinzufügen zu Discogs.');
      this.addErrorMessage.set(msg);
      this.toastService.showToast(msg, 'error');
    } finally {
      this.isAddingToCollection.set(false);
    }
  }

  private clearResultResetTimer(): void {
    if (this.resultResetTimerId !== null) {
      clearTimeout(this.resultResetTimerId);
      this.resultResetTimerId = null;
    }
  }

  handleReset(): void {
    this.clearResultResetTimer();
    this.scanResult.set(null);
    this.selectedMatchId.set(null);
    this.addSuccessMessage.set(null);
    this.addErrorMessage.set(null);
    this.placement.set(null);
    this.manualQuery.set('');
    this.isSearchingManual.set(false);
    this.isScanning.set(true);
    if (this.scannerService.scannerMode() !== 'hardware') {
      // Tracked, so leaving the screen right after an automatic reset cancels it
      if (this.timerId) clearTimeout(this.timerId);
      this.timerId = setTimeout(() => this.startScanner(), 100);
    }
  }
}
