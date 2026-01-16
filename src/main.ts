declare global {
    interface Window {
        __TAURI__: {
            core: {
                invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
                convertFileSrc: (path: string, protocol?: string) => string;
            };
        };
    }
}

interface ImageInfo {
    id: number;
    path: string;
    vote: number;
    times_shown: number;
}

interface Stats {
    total: number;
    voted: number;
}

const { invoke, convertFileSrc } = window.__TAURI__.core;

class SlideshowApp {
    private currentImage: ImageInfo | null = null;
    private delay: number = 5;
    private minDelay: number = 1;
    private maxDelay: number = 30;
    private timer: number | null = null;
    private progressTimer: number | null = null;
    private progressStart: number = 0;
    private isPaused: boolean = false;

    private elements = {
        loading: document.getElementById('loading')!,
        noImages: document.getElementById('no-images')!,
        slideshow: document.getElementById('slideshow')!,
        image: document.getElementById('current-image') as HTMLImageElement,
        stars: document.querySelectorAll('.star') as NodeListOf<HTMLElement>,
        statsText: document.getElementById('stats-text')!,
        delayText: document.getElementById('delay-text')!,
        progressFill: document.getElementById('progress-fill')!,
        helpOverlay: document.getElementById('help-overlay')!,
    };

    async init() {
        this.setupKeyboardHandlers();
        this.setupStarClickHandlers();

        try {
            // Load saved delay
            const savedDelay = await invoke<number>('get_delay');
            this.delay = Math.max(this.minDelay, Math.min(this.maxDelay, savedDelay));
            this.updateDelayDisplay();

            const count = await invoke<number>('scan_and_load');

            if (count === 0) {
                this.showNoImages();
            } else {
                await this.showSlideshow();
            }
        } catch (error) {
            console.error('Failed to initialize:', error);
            this.showNoImages();
        }
    }

    private showNoImages() {
        this.elements.loading.classList.add('hidden');
        this.elements.noImages.classList.remove('hidden');
    }

    private async showSlideshow() {
        this.elements.loading.classList.add('hidden');
        this.elements.slideshow.classList.remove('hidden');
        await this.updateStats();
        await this.nextImage();
    }

    private async nextImage() {
        this.stopTimer();

        try {
            const image = await invoke<ImageInfo | null>('get_next_image');

            if (!image) {
                return;
            }

            // Fade out current image
            this.elements.image.classList.add('fade-out');

            await new Promise(resolve => setTimeout(resolve, 150));

            this.currentImage = image;

            // Convert file path to asset URL for Tauri
            const assetUrl = this.convertToAssetUrl(image.path);
            this.elements.image.src = assetUrl;

            // Update stars display
            this.updateStars(image.vote);

            // Fade in new image
            this.elements.image.classList.remove('fade-out');

            // Update stats
            await this.updateStats();

            // Start timer for next image
            this.startTimer();
        } catch (error) {
            console.error('Failed to get next image:', error);
        }
    }

    private convertToAssetUrl(filePath: string): string {
        return convertFileSrc(filePath);
    }

    private updateStars(vote: number) {
        this.elements.stars.forEach((star, index) => {
            if (index < vote) {
                star.classList.add('filled');
            } else {
                star.classList.remove('filled');
            }
        });
    }

    private async updateStats() {
        try {
            const stats = await invoke<Stats>('get_stats');
            this.elements.statsText.textContent = `${stats.voted}/${stats.total} rated`;
        } catch (error) {
            console.error('Failed to get stats:', error);
        }
    }

    private startTimer() {
        this.progressStart = Date.now();
        this.updateDelayDisplay();

        // Progress bar animation
        this.progressTimer = window.setInterval(() => {
            const elapsed = Date.now() - this.progressStart;
            const progress = Math.min((elapsed / (this.delay * 1000)) * 100, 100);
            this.elements.progressFill.style.width = `${progress}%`;
        }, 50);

        // Next image timer
        this.timer = window.setTimeout(() => {
            this.nextImage();
        }, this.delay * 1000);
    }

    private stopTimer() {
        if (this.timer) {
            clearTimeout(this.timer);
            this.timer = null;
        }
        if (this.progressTimer) {
            clearInterval(this.progressTimer);
            this.progressTimer = null;
        }
        this.elements.progressFill.style.width = '0%';
    }

    private updateDelayDisplay() {
        this.elements.delayText.textContent = `${this.delay}s`;
    }

    private async vote(rating: number) {
        if (!this.currentImage) return;

        try {
            await invoke('vote_image', {
                path: this.currentImage.path,
                vote: rating,
            });

            this.currentImage.vote = rating;
            this.updateStars(rating);
            await this.updateStats();
        } catch (error) {
            console.error('Failed to vote:', error);
        }
    }

    private async deleteCurrentImage() {
        if (!this.currentImage) return;

        try {
            await invoke('delete_image', {
                path: this.currentImage.path,
            });

            // Move to next image after deletion
            await this.updateStats();
            await this.nextImage();
        } catch (error) {
            console.error('Failed to delete image:', error);
        }
    }

    private adjustDelay(delta: number) {
        const newDelay = Math.max(this.minDelay, Math.min(this.maxDelay, this.delay + delta));
        if (newDelay !== this.delay) {
            this.delay = newDelay;
            this.updateDelayDisplay();

            // Save to database
            invoke('set_delay', { delay: newDelay });

            // Restart timer with new delay
            if (this.timer) {
                this.stopTimer();
                this.startTimer();
            }
        }
    }

    private toggleHelp() {
        this.elements.helpOverlay.classList.toggle('hidden');
    }

    private setupKeyboardHandlers() {
        document.addEventListener('keydown', (event) => {
            // Ignore if help is shown and not pressing ? or Escape
            if (!this.elements.helpOverlay.classList.contains('hidden')) {
                if (event.key === '?' || event.key === 'Escape') {
                    this.toggleHelp();
                }
                return;
            }

            switch (event.key) {
                case ' ':
                case 'ArrowRight':
                case 'ArrowLeft':
                    event.preventDefault();
                    this.nextImage();
                    break;
                case '1':
                case '2':
                case '3':
                case '4':
                case '5':
                    this.vote(parseInt(event.key));
                    break;
                case '-':
                case '_':
                case 'ArrowDown':
                    this.adjustDelay(-1);
                    break;
                case '=':
                case '+':
                case 'ArrowUp':
                    this.adjustDelay(1);
                    break;
                case '?':
                    this.toggleHelp();
                    break;
                case 'd':
                case 'D':
                    this.deleteCurrentImage();
                    break;
                case 'Escape':
                case 'q':
                    invoke('exit_app');
                    break;
            }
        });
    }

    private setupStarClickHandlers() {
        this.elements.stars.forEach((star) => {
            star.addEventListener('click', () => {
                const vote = parseInt(star.dataset.vote || '0');
                if (vote >= 1 && vote <= 5) {
                    this.vote(vote);
                }
            });
        });
    }
}

// Initialize app when DOM is ready
document.addEventListener('DOMContentLoaded', () => {
    const app = new SlideshowApp();
    app.init();
});
