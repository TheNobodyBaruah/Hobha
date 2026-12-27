// Keeps a list at its newest words, unless the user has scrolled up to read. The chat and the thoughts use it.

/** This near to the end counts as the end. */
const NEAR = 40

export class Follow {
  /** False while the user reads something older. */
  atEnd = $state(true)
  #list = $state.raw<HTMLElement>()
  /** Where the list was, and how large, when it was last looked at. */
  #top = 0
  #size = ''
  #hidden = false

  /** Belongs on the element that scrolls: `{@attach follow.on}`. */
  readonly on = (list: HTMLElement) => {
    this.#list = list
    // In a narrower list the same words need more lines, and the end moves away without anyone scrolling.
    const watch = new ResizeObserver(() => this.keepUp())
    watch.observe(list)
    list.addEventListener('scroll', this.#scrolled)
    return () => {
      watch.disconnect()
      list.removeEventListener('scroll', this.#scrolled)
    }
  }

  /** Goes to the end, if the list was there before. */
  keepUp(): void {
    this.#notice()
    if (this.atEnd) this.#goToEnd()
  }

  toEnd(): void {
    this.atEnd = true
    this.#goToEnd()
  }

  readonly #scrolled = () => this.#notice()

  /**
   * Did the user scroll? The browser tells it late: there can be more words by then, or the list can have another size.
   * So being far from the end is not enough. Only who moves up, in a list that kept its size, wants to read.
   */
  #notice(): void {
    const list = this.#list
    if (!list) return
    if (!list.clientHeight) {
      this.#hidden = true // it says nothing about what the user wants, but where they were still counts
      return
    }
    if (this.#hidden) {
      this.#hidden = false
      if (!this.atEnd) list.scrollTop = this.#top // the browser forgets the place of what is hidden
      this.#look(list)
      return
    }
    const [top, size] = [this.#top, this.#size]
    this.#look(list)
    if (list.scrollHeight - list.scrollTop - list.clientHeight < NEAR) this.atEnd = true
    else if (list.scrollTop < top && this.#size === size) this.atEnd = false
  }

  #goToEnd(): void {
    if (!this.#list) return
    this.#list.scrollTop = this.#list.scrollHeight
    this.#look(this.#list)
  }

  #look(list: HTMLElement): void {
    this.#top = list.scrollTop
    this.#size = `${list.clientWidth} ${list.clientHeight}`
  }
}
