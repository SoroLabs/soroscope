export interface VirtualWindowInput {
  total: number;
  scrollTop?: number;
  viewportHeight: number;
  rowHeight: number;
  overscan?: number;
}

export interface VirtualWindow {
  startIndex: number;
  endIndex: number;
  paddingTop: number;
  paddingBottom: number;
}

export declare function computeVirtualWindow(input: VirtualWindowInput): VirtualWindow;
