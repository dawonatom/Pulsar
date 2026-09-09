const fs = require('fs');
const acorn = require('acorn');

let content = fs.readFileSync('src/main.tsx', 'utf8');
let attempts = 0;
const maxAttempts = 200; // There were around 50 errors

while (attempts < maxAttempts) {
    try {
        acorn.parse(content, { ecmaVersion: 2020, sourceType: 'module' });
        console.log("Success! No syntax errors found.");
        break;
    } catch (e) {
        if (e.loc) {
            const line = e.loc.line - 1; // acorn lines are 1-based
            const col = e.loc.column;
            
            // split content into lines
            let lines = content.split('\n');
            
            // In our case, the issue is that a comment swallowed the next line's code.
            // So we need to insert a newline. But where?
            // Usually, the error is at the exact position where the parser expected something else,
            // which often is right after the swallowed keyword or at the first invalid token.
            // To fix it, we look back on the same line to find the LAST `//` and insert a newline 
            // right before the text that caused the error, or right after the comment text.
            
            const errorLineText = lines[line];
            const commentIndex = errorLineText.lastIndexOf('//');
            
            if (commentIndex !== -1 && commentIndex < col) {
                // Find where the code should have started. The comment text is before the error column.
                // We'll insert a newline at the exact error column, or rather, let's try 
                // just replacing the first occurrence of a keyword after the comment.
                
                // For simplicity, let's inject a newline at the error column.
                const before = errorLineText.slice(0, col);
                const after = errorLineText.slice(col);
                lines[line] = before + '\n' + after;
                
                content = lines.join('\n');
                console.log(`Fixed error at line ${line + 1}, col ${col}`);
            } else {
                console.log(`Error at line ${line + 1}, col ${col}, but no '//' found before it.`);
                // Try to find the closest comment before the error on the same line
                // Let's just try to insert a newline at the error col anyway.
                const before = errorLineText.slice(0, col);
                const after = errorLineText.slice(col);
                lines[line] = before + '\n' + after;
                content = lines.join('\n');
                console.log(`Blindly inserted newline at line ${line + 1}, col ${col}`);
            }
        } else {
            console.log("Unknown error:", e);
            break;
        }
    }
    attempts++;
}

fs.writeFileSync('src/main.tsx', content);
console.log(`Finished after ${attempts} attempts.`);
