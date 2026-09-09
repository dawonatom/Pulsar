const fs = require('fs');
const { execSync } = require('child_process');

let attempts = 0;
const maxAttempts = 100;

while (attempts < maxAttempts) {
    try {
        execSync('npx prettier --write src/main.tsx', { stdio: 'pipe' });
        console.log("Prettier successfully formatted the file. All syntax errors fixed.");
        break;
    } catch (e) {
        const stderr = e.stderr ? e.stderr.toString() : '';
        const stdout = e.stdout ? e.stdout.toString() : '';
        const output = stderr + stdout;
        
        // Look for: SyntaxError: ... (line:col)
        // e.g. [error] src/main.tsx: SyntaxError: ';' expected. (23:14)
        const match = output.match(/\((\d+):(\d+)\)/);
        if (match) {
            const line = parseInt(match[1], 10) - 1;
            const col = parseInt(match[2], 10);
            
            let content = fs.readFileSync('src/main.tsx', 'utf8');
            let lines = content.split('\n');
            
            if (line < lines.length) {
                const errorLineText = lines[line];
                
                // Let's find the last '//' before or around this col
                const commentIndex = errorLineText.lastIndexOf('//', col + 50); // a bit of leeway
                
                if (commentIndex !== -1) {
                    // Try to guess where the actual code starts after the comment.
                    // Instead of a blind cut, let's cut right before the first known keyword
                    const sub = errorLineText.substring(commentIndex);
                    const kwMatch = sub.match(/(?:const |let |var |function |return |if |for |export |<|=>|; \} |setTimeout|document\.)/);
                    
                    if (kwMatch) {
                        const cutIndex = commentIndex + kwMatch.index;
                        const before = errorLineText.slice(0, cutIndex);
                        const after = errorLineText.slice(cutIndex);
                        lines[line] = before + '\n' + after;
                        console.log(`Fixed at line ${line+1} by splitting at keyword '${kwMatch[0].trim()}'`);
                    } else {
                        // Fallback: split at the error column
                        const before = errorLineText.slice(0, col);
                        const after = errorLineText.slice(col);
                        lines[line] = before + '\n' + after;
                        console.log(`Fixed at line ${line+1}, col ${col} blindly`);
                    }
                } else {
                    const before = errorLineText.slice(0, col);
                    const after = errorLineText.slice(col);
                    lines[line] = before + '\n' + after;
                    console.log(`Fixed at line ${line+1}, col ${col} blindly (no comment)`);
                }
                
                fs.writeFileSync('src/main.tsx', lines.join('\n'));
            }
        } else {
            console.log("Could not parse Prettier error:", output);
            break;
        }
    }
    attempts++;
}

console.log(`Done after ${attempts} iterations.`);
