// The signs in front of the headings of the list, drawn for this page: 24 × 24, a ball for the head
// and lines for the limbs, as the bodies are built. `o` is a filled ball, everything else a line.
const o=(x,y,r=2.3)=>`<circle cx="${x}" cy="${y}" r="${r}" class="ball"/>`,l=d=>`<path d="${d}"/>`,hot=d=>`<path d="${d}" class="hot"/>`;
const DRAWN={
  'Our picks':hot('M12 2.8 14.8 8.9 21.4 9.7 16.5 14.2 17.8 20.8 12 17.5 6.2 20.8 7.5 14.2 2.6 9.7 9.2 8.9Z'),
  // On one knee, on the way up.
  'Falling and getting up':o(8.5,8.5)+l('M9.5 12 11 16.5H16V21M11 16.5 6.5 21H3M9.5 12.5 14 14')+hot('M19 11V3M16 6 19 3 22 6'),
  // Leaning far over, arms out, one foot ahead.
  'Staying up after a push':o(15.5,4.5)+l('M14 8 11.5 14 6 20M11.5 14 16.5 16.5V21M13.5 9 20 11M13.5 9 8 6.5')+hot('M2 11H6M4 8.5 6.5 11 4 13.5'),
  // A thin and a heavy one.
  'Different bodies':o(6.5,5)+l('M6.5 8.5V15M6.5 15 5 21M6.5 15 8 21')+o(16.5,5)+l('M16.5 8.5C12.5 9.5 12 16 14.5 16.5H18.5C21 16 20.5 9.5 16.5 8.5M14.5 16.5V21M18.5 16.5V21'),
  'Walking':o(13,4)+l('M12.5 7.5 11.5 14 15.5 17 16.5 21M11.5 14 9.5 18 6 21M12.5 8.5 16.5 12M12.5 8.5 8 12.5'),
  // A large head on a small body, next to a measure.
  'Children':o(9.5,7.5,4)+l('M9.5 12.5V16.5M9.5 16.5 7 21M9.5 16.5 12 21M9.5 13.5 5 11.5M9.5 13.5 14 11.5')+hot('M19.5 3V21M17 3H19.5M17.5 9H19.5M17.5 15H19.5M17 21H19.5'),
  // A foot that sinks in, waves below.
  'Ground':l('M10 2V11H16')+l('M2 11H6M20 11H22')+hot('M2 16C4 14 6 14 8 16S12 18 14 16 18 14 22 16M2 21C4 19 6 19 8 21S12 23 14 21 18 19 22 21'),
  // One hand on the rail.
  'Holding on':o(9,5)+l('M9 8.5 10 15 8 21M10 15 13 21M9 9.5 17.5 10')+hot('M17.5 3V21'),
  'Collisions':o(6.5,5.5)+l('M7 9 6 15 3 21M6 15 9 21M7 10 10 12')+o(17.5,5.5)+l('M17 9 18 15 21 21M18 15 15 21M17 10 14 12')+hot('M12 3V6M9.8 4.2 10.8 7M14.2 4.2 13.2 7'),
  // A kick that lands.
  'Blows':o(6,5.5)+l('M7 9 9 14.5 7.5 21M9 14.5 17 11.5M7.2 10 3 13M7.2 10 11.5 9')+hot('M19.5 6.5 18.8 8.3M22 11H20.5M21 16 19.3 14.6'),
  // Two bones, the ball between them and the way it turns.
  'Joints':l('M5.5 21 8.5 9.5 20 4.5')+o(8.5,9.5,3)+hot('M17.5 9.5C17.5 14.5 14.5 17.5 10.5 18.5M17.5 9.5 15 11.5M17.5 9.5 19.8 11.8'),
  // Aiming with a stretched arm.
  'Holding a weapon':o(6,5)+l('M6 8.5V15M6 15 4 21M6 15 9 21M6 10H14')+hot('M14 11.5V8H21'),
  // A sight on the body.
  'Weapons and wounds':o(12,12,1.8)+l('M12 5A7 7 0 0 1 12 19 7 7 0 0 1 12 5')+hot('M12 2V7M12 17V22M2 12H7M17 12H22'),
  // Bent over a stick.
  'Old and heavy bodies hit':o(14,6)+l('M12.5 9C9 10 8.5 13 9 15.5L7 21M9 15.5 12.5 21M12.5 10 17 13')+hot('M17 21V12.5'),
  // A heart with its beat.
  'Vital places':l('M12 20.5C5 15.5 2.5 12 3 8.5 3.6 4.3 9 3.2 12 7.3 15 3.2 20.4 4.3 21 8.5 21.5 12 19 15.5 12 20.5')+hot('M5.5 12H9L10.5 9 13 15 14.5 12H18.5'),
  'Fire':l('M12 2.5C13 7 18.5 9 18.5 14.8A6.5 6.5 0 0 1 5.5 14.8C5.5 11.5 7.5 10 8 7.5 9.5 8.5 10 9.5 10.2 11 12 9 12.6 6 12 2.5')+hot('M12 13C12.5 15 14.5 15.6 14.5 17.7A2.5 2.5 0 0 1 9.5 17.7C9.5 15.6 11.5 15 12 13')
};
export const sign=name=>`<svg class="sign" viewBox="0 0 24 24" aria-hidden="true">${DRAWN[name]||''}</svg>`;
