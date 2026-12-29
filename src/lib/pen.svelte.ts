/** How the next notes will be. Kept while going from one melody to another. */
export const pen = $state({
  /** Distance between the lines that notes stick to, in ticks. */
  grid: 240,
  length: 240,
  velocity: 100,
  /** Write only notes of the song's key. */
  onlyKey: false,
  /** Move what is recorded to the closest line. */
  correct: true,
});
